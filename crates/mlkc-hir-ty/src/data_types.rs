//! The resolved shape of one data type: its fields, its constructors, and its labels.
//!
//! A data type is the one declaration whose meaning a reader needs beyond the type of an
//! entity: a constructor call has to know the field types of the constructor, a pattern has to
//! know the full field list, and a field read has to know the total labels and the shape of
//! every constructor ([ADR-0035], [ADR-0040]).
//!
//! The types here are the resolved ones: a field that mentions a parameter of the data holds
//! that parameter as [`Ty::Param`], owned by the data type, and a reader instantiates it at a
//! use the way it instantiates a signature ([ADR-0034], [ADR-0038]).
//!
//! [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
//! [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
//! [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md

use mlkc_hir_def::{AdtRef, Kind, Name, Visibility};

use crate::ty::Ty;

/// One field of a data type or of a constructor, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldType {
    /// The label the field is declared under; `None` when it is positional.
    pub label: Option<Name>,
    /// The resolved type of the field.
    pub ty: Ty,
}

/// One constructor of a data type, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorType {
    /// The name the constructor is declared under.
    pub name: Name,
    /// How far the constructor is visible.
    pub visibility: Visibility,
    /// The fields written in the constructor's own parentheses, in order.
    pub fields: Vec<FieldType>,
    /// Whether the constructor is the primary one.
    pub primary: bool,
}

/// The resolved shape of one data type.
///
/// It holds the header fields, every constructor with its own fields, and the total labels:
/// the header fields, followed by the labels every constructor of a closed type declares with
/// one type ([ADR-0035]). The parameters of the data are held as [`Ty::Param`]s of the data, so
/// a field type reads as it was written, and a use substitutes them.
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTypes {
    /// The data type the shape belongs to.
    adt: AdtRef,
    /// The parameters of the data, as the parameters of the data's own type variables.
    parameters: Vec<Ty>,
    /// The kinds of the parameters, in the order they are declared.
    parameter_kinds: Vec<Kind>,
    /// The header fields, in the order they are declared.
    header: Vec<FieldType>,
    /// The constructors, in the order they are declared.
    constructors: Vec<ConstructorType>,
    /// The total labels: the header fields first, then the repeated labels of a closed type.
    total_labels: Vec<FieldType>,
    /// Whether the data type is open outside its module ([ADR-0035], [ADR-0040]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    open: bool,
    /// Whether the data type exposes the generated type pattern.
    type_pattern: bool,
    /// Whether the data type itself is public.
    public: bool,
}

impl DataTypes {
    /// The resolved shape of a data type.
    pub fn new(
        adt: impl Into<AdtRef>,
        parameters: Vec<Ty>,
        header: Vec<FieldType>,
        constructors: Vec<ConstructorType>,
        open: bool,
        type_pattern: bool,
        public: bool,
    ) -> Self {
        let total_labels = total_labels(&header, &constructors);

        Self {
            adt: adt.into(),
            parameters,
            parameter_kinds: Vec::new(),
            header,
            constructors,
            total_labels,
            open,
            type_pattern,
            public,
        }
    }

    /// The shape, with the kinds of the data's parameters.
    ///
    /// A data type of a module is read with the kinds its declaration writes, and a reader
    /// reaches them through the module surface; the shape holds them where the declaration is
    /// not reachable that way --- for a data type a body declares ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub fn with_parameter_kinds(mut self, kinds: Vec<Kind>) -> Self {
        self.parameter_kinds = kinds;

        self
    }

    /// The data type the shape belongs to.
    pub fn adt(&self) -> &AdtRef {
        &self.adt
    }

    /// The parameters of the data, as parameters of its own type variables.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The kinds of the parameters, in the order they are declared.
    pub fn parameter_kinds(&self) -> &[Kind] {
        &self.parameter_kinds
    }

    /// The header fields, in the order they are declared.
    pub fn header(&self) -> &[FieldType] {
        &self.header
    }

    /// The constructors, in the order they are declared.
    pub fn constructors(&self) -> &[ConstructorType] {
        &self.constructors
    }

    /// The total labels: the header fields first.
    pub fn total_labels(&self) -> &[FieldType] {
        &self.total_labels
    }

    /// The shape with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        let parameters: Vec<Ty> = self.parameters.iter().map(&mut *f).collect();
        let mut field = |field: &FieldType| {
            FieldType {
                label: field.label.clone(),
                ty: f(&field.ty),
            }
        };

        Self::new(
            self.adt.clone(),
            parameters,
            self.header.iter().map(&mut field).collect(),
            self.constructors
                .iter()
                .map(|constructor| {
                    ConstructorType {
                        name: constructor.name.clone(),
                        visibility: constructor.visibility,
                        fields: constructor.fields.iter().map(&mut field).collect(),
                        primary: constructor.primary,
                    }
                })
                .collect(),
            self.open,
            self.type_pattern,
            self.public,
        )
        .with_parameter_kinds(self.parameter_kinds.clone())
    }

    /// Whether the data type is open outside its module.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the data type exposes the generated type pattern.
    pub fn has_type_pattern(&self) -> bool {
        self.type_pattern
    }

    /// Whether the data type itself is public.
    pub fn is_public(&self) -> bool {
        self.public
    }

    /// Whether the type is a closed single-constructor type.
    ///
    /// Such a type needs no tag, and a pattern of its constructor is irrefutable
    /// ([ADR-0035], [ADR-0040]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub fn is_single_constructor_closed(&self) -> bool {
        !self.open && self.constructors.len() == 1
    }

    /// The constructor declared under `name`, by its place in the declaration.
    pub fn constructor_named(&self, name: &Name) -> Option<usize> {
        self.constructors
            .iter()
            .position(|constructor| &constructor.name == name)
    }

    /// The primary constructor, by its place in the declaration.
    pub fn primary(&self) -> Option<usize> {
        self.constructors
            .iter()
            .position(|constructor| constructor.primary)
    }

    /// The constructor the type pattern views, where the data type exposes one.
    pub fn type_pattern_constructor(&self) -> Option<usize> {
        if self.type_pattern {
            (self.constructors.len() == 1).then_some(0)
        } else {
            None
        }
    }

    /// The full fields of a constructor: the header fields, then the constructor's own.
    pub fn full_fields(&self, constructor: usize) -> impl Iterator<Item = &FieldType> {
        self.header
            .iter()
            .chain(self.constructors[constructor].fields.iter())
    }

    /// How many fields a constructor takes in full.
    pub fn full_field_count(&self, constructor: usize) -> usize {
        self.header.len() + self.constructors[constructor].fields.len()
    }

    /// The place of a label in the full field list of a constructor.
    pub fn field_index(&self, constructor: usize, label: &Name) -> Option<usize> {
        self.full_fields(constructor)
            .position(|field| field.label.as_ref() == Some(label))
    }

    /// The full field at a position of a constructor.
    pub fn field_at(&self, constructor: usize, position: usize) -> Option<&FieldType> {
        self.full_fields(constructor).nth(position)
    }

    /// The type of a constructor: the full fields, then the data itself.
    ///
    /// The parameters of the data stay parameters of the data; a use instantiates them
    /// ([ADR-0034], [ADR-0035]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub fn constructor_type(&self, constructor: usize) -> Ty {
        Ty::function(
            self.full_fields(constructor)
                .map(|field| field.ty.clone())
                .collect(),
            Ty::Adt {
                adt: self.adt.clone(),
                args: self.parameters.clone(),
            },
        )
    }

    /// The type of a total label, if the label is total.
    pub fn total_label(&self, label: &Name) -> Option<&Ty> {
        self.total_labels
            .iter()
            .find(|field| field.label.as_ref() == Some(label))
            .map(|field| &field.ty)
    }

    /// The representation tag of a constructor.
    ///
    /// A closed type tags its constructors in declaration order. An open type numbers its
    /// public constructors first, in the order they are declared, and its private ones after
    /// them ([ADR-0040]). A private data type has no client that could observe the tags of its
    /// own constructors, and numbers them in declaration order like a closed one.
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub fn tag(&self, constructor: usize) -> u32 {
        if !self.open {
            return constructor as u32;
        }

        let public = self.constructors[constructor].visibility.is_public();
        let position = self
            .constructors
            .iter()
            .take(constructor)
            .filter(|other| other.visibility.is_public() == public)
            .count() as u32;

        if public {
            position
        } else {
            let public_count = self
                .constructors
                .iter()
                .filter(|other| other.visibility.is_public())
                .count() as u32;

            public_count + position
        }
    }
}

/// The total labels of a data type: the header fields, and the labels every constructor
/// declares with one type.
///
/// Comparing the resolved types is what the design asks for: two written types that normalize
/// to one are one ([ADR-0034], [ADR-0035]). This is the view inside the module that declares
/// the type, where every constructor is visible; what an open type shows to another module is
/// the smaller public view of [`DataInterface`](mlkc_hir_def::Interface), and a reader outside
/// the module asks it.
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
fn total_labels(header: &[FieldType], constructors: &[ConstructorType]) -> Vec<FieldType> {
    let mut labels = header.to_vec();

    if constructors.is_empty() {
        return labels;
    }

    let mut repeated: Option<Vec<Name>> = None;

    for constructor in constructors {
        let own: Vec<Name> = constructor
            .fields
            .iter()
            .filter_map(|field| field.label.clone())
            .collect();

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
        if labels
            .iter()
            .any(|field| field.label.as_ref() == Some(&label))
        {
            continue;
        }

        let mut types = constructors.iter().filter_map(|constructor| {
            constructor
                .fields
                .iter()
                .find(|field| field.label.as_ref() == Some(&label))
                .map(|field| &field.ty)
        });
        let Some(ty) = types.next() else {
            continue;
        };

        if types.all(|other| other == ty) {
            labels.push(FieldType {
                label: Some(label),
                ty: ty.clone(),
            });
        }
    }

    labels
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, AdtLoc, Attributes, EntityData, EntityLoc, ItemSyntaxLoc, ItemTreeBuilder,
        ModuleId, Name, PathRoot, PlainPath, PlainPathId, Visibility,
    };
    use mlkc_vfs::FileId;

    use super::{ConstructorType, DataTypes, FieldType};
    use crate::ty::Ty;

    fn adt(name: &str) -> EntityLoc<AdtLoc> {
        let mut builder = ItemTreeBuilder::new(
            ModuleId(FileId::from_raw(0)),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
        );
        builder.declare(
            Some(Name::new(name)),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );

        let tree = builder.finish();
        let (item, _) = tree
            .entities()
            .next()
            .expect("the data type to be declared");

        EntityLoc {
            module: tree.module(),
            item: AdtLoc::try_from(item).expect("a data type"),
        }
    }

    fn data(name: &str, header: Vec<FieldType>, constructors: Vec<ConstructorType>) -> DataTypes {
        DataTypes::new(
            adt(name),
            Vec::new(),
            header,
            constructors,
            false,
            false,
            true,
        )
    }

    fn field(label: &str, ty: Ty) -> FieldType {
        FieldType {
            label: Some(mlkc_hir_def::Name::new(label)),
            ty,
        }
    }

    fn constructor(name: &str, fields: Vec<FieldType>) -> ConstructorType {
        ConstructorType {
            name: mlkc_hir_def::Name::new(name),
            visibility: Visibility::Public,
            fields,
            primary: false,
        }
    }

    #[test]
    fn a_header_field_is_total_in_every_constructor() {
        let int = Ty::Error;
        let shape = data("Animal", vec![field("name", int.clone())], vec![
            constructor("Dog", vec![field("age", int.clone())]),
            constructor("Cat", vec![field("lives", int.clone())]),
        ]);

        assert_eq!(shape.full_field_count(0), 2);
        assert_eq!(
            shape.field_index(0, &mlkc_hir_def::Name::new("age")),
            Some(1)
        );
        assert_eq!(
            shape.total_label(&mlkc_hir_def::Name::new("name")),
            Some(&int)
        );
        assert_eq!(shape.total_label(&mlkc_hir_def::Name::new("age")), None);
    }

    #[test]
    fn a_repeated_label_is_total_when_every_constructor_declares_one_type() {
        let int = Ty::Error;
        let shape = data("Shape", Vec::new(), vec![
            constructor("Circle", vec![field("radius", int.clone())]),
            constructor("Dot", vec![field("radius", int.clone())]),
        ]);

        assert_eq!(
            shape.total_label(&mlkc_hir_def::Name::new("radius")),
            Some(&int)
        );
        assert_eq!(shape.tag(0), 0);
        assert_eq!(shape.tag(1), 1);
    }

    #[test]
    fn an_open_type_tags_public_constructors_first() {
        let int = Ty::Error;
        let shape = DataTypes::new(
            adt("Open"),
            Vec::new(),
            Vec::new(),
            vec![
                constructor("A", vec![]),
                ConstructorType {
                    name: mlkc_hir_def::Name::new("Hidden"),
                    visibility: Visibility::Private,
                    fields: vec![],
                    primary: false,
                },
                constructor("B", vec![field("value", int)]),
            ],
            true,
            false,
            true,
        );

        assert_eq!(shape.tag(0), 0);
        assert_eq!(shape.tag(1), 2);
        assert_eq!(shape.tag(2), 1);
        assert_eq!(shape.total_label(&mlkc_hir_def::Name::new("value")), None);
    }
}
