//! What a module shows to the modules that read it.
//!
//! An interface is a function of the module's own text alone: the projection of an item tree
//! onto what another module may read. It is the value a resolution reads of another module,
//! and the key of everything that read it ([ADR-0008], [ADR-0016]).
//!
//! [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
//! [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md

use mlkc_stdx::FxIndexMap;

use crate::{
    def_map::Namespace,
    id::{AdtLoc, EntityLoc, ItemLoc, ItemLocLike},
    item_data::{AdtData, EntityData, FieldData, Visibility},
    item_tree::ItemTree,
    kind::Kind,
    name::Name,
    path::PlainPathId,
    type_ref::TypeRef,
};

/// What a module shows to the modules that name it.
///
/// It holds the path the module is called by and the names it exports --- the ones it declares
/// publicly, and the ones a public `use` brings in --- and nothing behind them: an exported
/// name is either a name of this module or the path a re-export wrote, left unresolved.
/// A module is therefore never read while an interface is built, and an interface can be
/// compared, retained, and serialized on its own ([ADR-0008], [ADR-0010]).
///
/// [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
/// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    /// The path the module is called by in its project.
    path: PlainPathId,
    /// The names the module exports, in the order it declares them.
    exports: FxIndexMap<Name, Export>,
    /// What each exported data type shows of its constructors and labels.
    datas: FxIndexMap<EntityLoc<AdtLoc>, DataInterface>,
}

/// What one exported name of a module denotes to the modules that read it.
///
/// The namespaces a name is declared in are the namespaces of the kind of the entity:
/// a data type is a type, and a function and a constant are values. What an import
/// brings in is different: which namespace it lands in is what the path it wrote resolves to,
/// and a module alone cannot say, so the path is held for the modules that read the interface.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Export {
    /// The entity the module declares under this name, where a type belongs.
    pub ty: Option<EntityLoc>,
    /// The entity the module declares under this name, where a value belongs.
    pub value: Option<EntityLoc>,
    /// The entity the module declares under this name, where a class belongs.
    pub class: Option<EntityLoc>,
    /// The entity the module declares under this name, where an impl belongs.
    pub implementation: Option<EntityLoc>,
    /// The path a public `use` of the name wrote, as it wrote it: unresolved.
    pub reexport: Option<PlainPathId>,
}

impl Export {
    /// The entity the name denotes in `namespace`, if the module declares one there.
    pub fn entity(&self, namespace: Namespace) -> Option<&EntityLoc> {
        match namespace {
            Namespace::Ty => self.ty.as_ref(),
            Namespace::Value => self.value.as_ref(),
            Namespace::Class => self.class.as_ref(),
            Namespace::Impl => self.implementation.as_ref(),
            // An entity of the module is never in the module namespace: only a name an import
            // brings in is, and what it is is what the import resolves to.
            Namespace::Module => None,
        }
    }

    /// Whether the name denotes nothing at all.
    pub fn is_empty(&self) -> bool {
        self.ty.is_none()
            && self.value.is_none()
            && self.class.is_none()
            && self.implementation.is_none()
            && self.reexport.is_none()
    }
}

/// What a data type shows of itself to the modules that read it.
///
/// It holds names and flags, never a type or a body: the public constructors in declaration
/// order, the header fields, the public total labels, and whether the type is open or exposes
/// a type pattern ([ADR-0035], [ADR-0038]). A private constructor's own name and a field that
/// only a private constructor declares are not in it.
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataInterface {
    /// The kinds of the parameters, in the order they are declared.
    parameters: Vec<Kind>,
    /// The public constructors, in the order they are declared.
    constructors: Vec<Name>,
    /// The header fields, in the order they are declared.
    header_fields: Vec<Name>,
    /// The public total labels: the header fields and the labels every constructor declares
    /// with one type, in the order the header declares them and then the order the first
    /// constructor declares the rest.
    total_labels: Vec<Name>,
    /// Whether the data type exposes the generated type pattern.
    type_pattern: bool,
    /// Whether the data type is open outside its module.
    open: bool,
}

impl DataInterface {
    /// What the data type shows, read from its declaration.
    fn of(data: &AdtData) -> Self {
        let parameters = data
            .parameters
            .iter()
            .map(|parameter| parameter.kind.clone())
            .collect();
        let constructors: Vec<Name> = data
            .constructors
            .iter()
            .filter(|constructor| constructor.visibility.is_public())
            .map(|constructor| constructor.name.clone())
            .collect();
        let header_fields = labels(&data.fields);

        // A repeated label is total when every constructor declares it with one type; only
        // a closed type exposes one, since an open type has alternatives a client cannot see.
        let mut total_labels = header_fields.clone();

        if !data.open && !data.constructors.is_empty() {
            let mut repeated: Option<Vec<Name>> = None;

            for constructor in &data.constructors {
                let own = labels(&constructor.fields);
                repeated = Some(match repeated {
                    None => own,
                    Some(labels) => {
                        labels
                            .into_iter()
                            .filter(|label| own.contains(label))
                            .collect()
                    },
                });
            }

            for label in repeated.unwrap_or_default() {
                if !total_labels.contains(&label) && field_types_agree(&data.constructors, &label) {
                    total_labels.push(label);
                }
            }
        }

        Self {
            parameters,
            constructors,
            header_fields,
            total_labels,
            type_pattern: data.type_pattern,
            open: data.open,
        }
    }

    /// The kinds of the parameters, in the order they are declared.
    ///
    /// The kind is lexical and ground ([ADR-0034]); it is here because a module that writes an
    /// application of the data type has to know the arity and the kinds of its arguments, and
    /// resolving a written type may not read the typed surface of another module ([ADR-0038]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn parameters(&self) -> &[Kind] {
        &self.parameters
    }

    /// The public constructors, in the order they are declared.
    pub fn constructors(&self) -> &[Name] {
        &self.constructors
    }

    /// The header fields, in the order they are declared.
    pub fn header_fields(&self) -> &[Name] {
        &self.header_fields
    }

    /// The public total labels, header fields first.
    pub fn total_labels(&self) -> &[Name] {
        &self.total_labels
    }

    /// Whether the data type exposes the generated type pattern.
    pub fn has_type_pattern(&self) -> bool {
        self.type_pattern
    }

    /// Whether the data type is open outside its module.
    pub fn is_open(&self) -> bool {
        self.open
    }
}

/// The names of the fields that declare one, in the order they are written.
fn labels(fields: &[FieldData]) -> Vec<Name> {
    fields
        .iter()
        .filter_map(|field| field.label.clone())
        .collect()
}

/// Whether every constructor declares `label`, and every declaration writes the same type.
///
/// Comparing the written types is conservative: two types that normalize to one but are
/// written differently are not known to agree here, and a label they agree on is not listed as
/// total by the interface. Listing one that is not total would be the unsound direction, and
/// this is the sound one.
fn field_types_agree(constructors: &[crate::item_data::ConstructorData], label: &Name) -> bool {
    let mut types: Option<&TypeRef> = None;

    for constructor in constructors {
        let Some(field) = constructor
            .fields
            .iter()
            .find(|field| field.label.as_ref() == Some(label))
        else {
            return false;
        };

        match types {
            None => types = Some(&field.ty),
            Some(ty) if ty == &field.ty => {},
            Some(_) => return false,
        }
    }

    types.is_some()
}

impl Interface {
    /// The interface of a module: what its item tree shows.
    ///
    /// An entity the module does not export is not in it: a private declaration is a name of
    /// the module and not of the modules that read it, and an `impl` has no name of its own.
    /// The first declaration of a name wins, as it does in the scope of the module.
    pub fn of(tree: &ItemTree) -> Self {
        let mut exports: FxIndexMap<Name, Export> = FxIndexMap::default();
        let mut datas: FxIndexMap<EntityLoc<AdtLoc>, DataInterface> = FxIndexMap::default();

        for (item, id) in tree.entities() {
            let Some(name) = item.name() else {
                continue;
            };

            let data = tree.entity(id).data();

            if !data.visibility().is_some_and(Visibility::is_public) {
                continue;
            }

            let export = exports.entry(name.clone()).or_default();

            match data {
                // What an import brings in is the path it wrote: which namespace the name
                // lands in is what that path resolves to.
                EntityData::Use(data) => {
                    if export.reexport.is_none() {
                        export.reexport = Some(data.path.clone());
                    }
                },
                EntityData::Adt(data) => {
                    let entity = EntityLoc {
                        module: tree.module(),
                        item: item.clone(),
                    };

                    // A data type is a name of the type namespace; a primary constructor is
                    // also a value name, which the interface will record when the nested
                    // constructor namespaces are read.
                    export.ty.get_or_insert_with(|| entity.clone());

                    if let ItemLoc::Adt(adt) = item {
                        datas.insert(
                            EntityLoc {
                                module: tree.module(),
                                item: adt.clone(),
                            },
                            DataInterface::of(data),
                        );
                    }
                },
                data => {
                    let entity = EntityLoc {
                        module: tree.module(),
                        item: item.clone(),
                    };

                    for &namespace in data.kind().namespaces() {
                        match namespace {
                            Namespace::Ty => export.ty.get_or_insert_with(|| entity.clone()),
                            Namespace::Value => export.value.get_or_insert_with(|| entity.clone()),
                            Namespace::Class => export.class.get_or_insert_with(|| entity.clone()),
                            Namespace::Impl => {
                                export.implementation.get_or_insert_with(|| entity.clone())
                            },
                            Namespace::Module => continue,
                        };
                    }
                },
            }
        }

        Self {
            path: tree.path(),
            exports,
            datas,
        }
    }

    /// The path the module is called by in its project.
    pub fn path(&self) -> &PlainPathId {
        &self.path
    }

    /// What an exported name denotes, if the module exports one.
    pub fn export(&self, name: &Name) -> Option<&Export> {
        self.exports.get(name)
    }

    /// What an exported data type shows of its constructors and labels.
    pub fn data(&self, data: &EntityLoc<AdtLoc>) -> Option<&DataInterface> {
        self.datas.get(data)
    }

    /// The names the module exports, in the order it declares them.
    pub fn exports(&self) -> impl Iterator<Item = (&Name, &Export)> {
        self.exports.iter()
    }

    /// How many names the module exports.
    pub fn len(&self) -> usize {
        self.exports.len()
    }

    /// Whether the module exports no name at all.
    pub fn is_empty(&self) -> bool {
        self.exports.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use mlkc_vfs::FileId;

    use super::{EntityData, Interface, ItemLocLike, Name, Visibility};
    use crate::{
        id::{AdtLoc, ItemKind, ItemLoc, ModuleId},
        item_data::{
            AdtData, Attributes, ConstructorData, FieldData, FunctionData, Signature, UseData,
        },
        item_tree::{ItemSyntaxLoc, ItemTree, ItemTreeBuilder},
        path::{PathAnchor, PathData, PathRoot, PlainPath, PlainPathId},
        type_ref::TypeRef,
    };

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    fn path(name: &str) -> PlainPathId {
        PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new(name)]))
    }

    fn builder() -> ItemTreeBuilder {
        ItemTreeBuilder::new(module(), path("main"))
    }

    /// The data of a data type, named for the reader: a name lives in the entity's loc, and the
    /// builder mints it from what `declare` is given.
    fn adt(_name: &str, visibility: Visibility) -> EntityData {
        EntityData::Adt(AdtData {
            attributes: Attributes::default(),
            visibility,
            ..AdtData::default()
        })
    }

    fn import(name: &str, visibility: Visibility) -> EntityData {
        EntityData::Use(UseData {
            path: path(name),
            alias: None,
            visibility,
        })
    }

    /// A field of a data type or of a constructor, written with a type name.
    fn field(label: &str, ty: &str) -> FieldData {
        FieldData {
            label: Some(Name::new(label)),
            ty: TypeRef::Path(PathData::ident(Name::new(ty), PathAnchor::Unresolved)),
        }
    }

    /// One constructor of a data type.
    fn constructor(name: &str, visibility: Visibility, fields: Vec<FieldData>) -> ConstructorData {
        ConstructorData {
            name: Name::new(name),
            visibility,
            fields,
            primary: false,
        }
    }

    /// A data type with its constructors, header fields, and flags.
    fn data(
        visibility: Visibility,
        fields: Vec<FieldData>,
        constructors: Vec<ConstructorData>,
        type_pattern: bool,
        open: bool,
    ) -> EntityData {
        EntityData::Adt(AdtData {
            attributes: Attributes::default(),
            visibility,
            parameters: Vec::new(),
            fields,
            constructors,
            open,
            type_pattern,
            ..AdtData::default()
        })
    }

    /// The name of a data type the tree declares.
    fn data_loc(tree: &ItemTree, name: &str) -> crate::id::EntityLoc<AdtLoc> {
        tree.entities()
            .find(|(item, _)| item.name() == Some(&Name::new(name)))
            .map(|(item, _)| {
                crate::id::EntityLoc {
                    module: tree.module(),
                    item: AdtLoc::try_from(item.clone()).expect("a data type"),
                }
            })
            .expect("the data type to be declared")
    }

    #[test]
    fn an_interface_holds_the_public_names_of_a_module_and_the_path_it_is_called_by() {
        let mut builder = builder();
        builder.declare(
            Some(Name::new("Int")),
            adt("Int", Visibility::Public),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("helper")),
            adt("helper", Visibility::Private),
            ItemSyntaxLoc::root().child(1),
        );
        builder.declare(
            Some(Name::new("Unit")),
            import("Unit", Visibility::Public),
            ItemSyntaxLoc::root().child(2),
        );

        let interface = Interface::of(&builder.finish());

        assert_eq!(interface.path().to_string(), "project::main");
        assert_eq!(interface.len(), 2);

        let int = interface
            .export(&Name::new("Int"))
            .expect("`Int` to be exported");
        assert_eq!(
            int.ty.as_ref().map(|loc| loc.item.clone()),
            Some(ItemLoc::new(ItemKind::Adt, Some(Name::new("Int")), 0))
        );
        assert_eq!(int.reexport, None);

        // A private name is a name of the module, and not one the modules that read it see.
        assert_eq!(interface.export(&Name::new("helper")), None);

        // A public import is a re-export: the path is held as the module wrote it.
        let unit = interface
            .export(&Name::new("Unit"))
            .expect("`Unit` to be exported");
        assert_eq!(
            unit.reexport.as_ref().map(ToString::to_string),
            Some("project::Unit".to_owned())
        );
        assert!(unit.ty.is_none() && unit.value.is_none());
    }

    #[test]
    fn an_import_the_module_did_not_write_is_not_exported() {
        let mut builder = builder();
        builder.declare_prelude(&crate::prelude::PreludeImport::new(
            Name::new("Int"),
            path("Int"),
        ));

        let interface = Interface::of(&builder.finish());

        // The prelude import is private: it is a name of the module, and not one it shows.
        assert!(interface.is_empty());
    }

    #[test]
    fn the_first_declaration_of_a_name_wins_in_an_interface() {
        let mut builder = builder();
        builder.declare(
            Some(Name::new("Box")),
            adt("Box", Visibility::Public),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("Box")),
            EntityData::Function(FunctionData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                signature: Signature::default(),
                ..FunctionData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let interface = Interface::of(&builder.finish());

        // A data type and a function of one name are in different namespaces, and both are shown.
        let export = interface
            .export(&Name::new("Box"))
            .expect("`Box` to be exported");
        assert_eq!(
            export.ty.as_ref().map(|loc| loc.item.kind()),
            Some(ItemKind::Adt)
        );
        assert_eq!(
            export.value.as_ref().map(|loc| loc.item.kind()),
            Some(ItemKind::Function)
        );
    }

    #[test]
    fn a_data_interface_shows_the_public_constructors_and_the_type_pattern() {
        let mut builder = builder();
        builder.declare(
            Some(Name::new("Email")),
            data(
                Visibility::Public,
                vec![field("value", "String")],
                vec![constructor("MkEmail", Visibility::Private, Vec::new())],
                true,
                false,
            ),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("Opened")),
            data(
                Visibility::Public,
                vec![field("value", "String")],
                vec![
                    constructor("First", Visibility::Private, Vec::new()),
                    constructor("Second", Visibility::Public, Vec::new()),
                ],
                false,
                true,
            ),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();
        let interface = Interface::of(&tree);

        // A single private constructor of a cased type is covered by the type pattern, so the
        // constructor's own name is not shown and the pattern is.
        let email = interface
            .data(&data_loc(&tree, "Email"))
            .expect("`Email` to show its data");
        assert!(email.constructors().is_empty());
        assert_eq!(email.header_fields(), [Name::new("value")]);
        assert_eq!(email.total_labels(), [Name::new("value")]);
        assert!(email.has_type_pattern());
        assert!(!email.is_open());

        // A private alternative in a multi-constructor type is not shown, and the type is open.
        let opened = interface
            .data(&data_loc(&tree, "Opened"))
            .expect("`Opened` to show its data");
        assert_eq!(opened.constructors(), [Name::new("Second")]);
        assert!(opened.is_open());
        assert!(!opened.has_type_pattern());
    }

    #[test]
    fn a_repeated_label_is_total_when_every_constructor_declares_it_with_one_type() {
        let mut builder = builder();
        builder.declare(
            Some(Name::new("Animal")),
            data(
                Visibility::Public,
                Vec::new(),
                vec![
                    constructor("Dog", Visibility::Public, vec![
                        field("name", "String"),
                        field("age", "Int"),
                    ]),
                    constructor("Cat", Visibility::Public, vec![
                        field("name", "String"),
                        field("lives", "Int"),
                    ]),
                ],
                false,
                false,
            ),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("Value")),
            data(
                Visibility::Public,
                Vec::new(),
                vec![
                    constructor("IntValue", Visibility::Public, vec![field("value", "Int")]),
                    constructor("TextValue", Visibility::Public, vec![field(
                        "value", "String",
                    )]),
                ],
                false,
                false,
            ),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();
        let interface = Interface::of(&tree);

        // `name` is declared by every constructor with one type, and `age` and `lives` are only
        // declared once each.
        let animal = interface
            .data(&data_loc(&tree, "Animal"))
            .expect("`Animal` to show its data");
        assert_eq!(animal.total_labels(), [Name::new("name")]);

        // `value` is declared by both constructors with two types, so it is not total.
        let value = interface
            .data(&data_loc(&tree, "Value"))
            .expect("`Value` to show its data");
        assert!(value.total_labels().is_empty());
    }
}
