//! The observable data of an entity: everything a dependent may read.
//!
//! The data of an entity is a value of its own.
//! It owns the paths and the type references it names, so it can be compared, retained,
//! and serialized without the item tree it was cut from,
//! and a dependent keys on the data it read instead of on the whole module surface ([ADR-0010]).
//!
//! [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md

use crate::{
    def_map::LocalScope,
    id::{AdtLoc, AliasLoc, EntityLoc, ItemKind, ItemLoc, ModuleId},
    kind::Kind,
    macros::{define_entity_data, for_each_item_kind},
    name::Name,
    path::PlainPathId,
    type_ref::{TypeRef, TypeVarId},
};

/// How far an entity is visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Visibility {
    /// Visible to every module of the project.
    Public,
    /// Visible only inside the module that declares the entity.
    #[default]
    Private,
}

impl Visibility {
    /// Whether the entity is visible outside its module.
    pub fn is_public(self) -> bool {
        matches!(self, Self::Public)
    }
}

/// What a declaration says about itself that is neither its type nor its visibility: the
/// attributes written in front of it.
///
/// The attributes the language has are fields and not a table: an attribute is a thing the
/// compiler knows what to do with, and a flag is what reading one costs.
/// An attribute nothing knows is a mistake of the module rather than an attribute of it,
/// and the HIR has nowhere to put it, which is what lets a reader report one.
///
/// An attribute of a name that is not one of these is a diagnostic, not a field a caller has
/// to read: a hash table of the unknown ones can be added when the language has an attribute
/// that is not a thing the compiler decides on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Attributes {
    /// `#[builtin]`: the entity is a builtin of the language, so what it means is the
    /// compiler's, and the declaration is what puts its name in the scope of the module.
    pub builtin: bool,
    /// `#[extern]`: the entity is implemented outside the project, so it has no body here.
    pub external: bool,
    /// `#[entry]`: the function is where a program begins.
    ///
    /// A project declares at most one, and a host calls it from outside. What a declaration
    /// alone cannot say is checked by the stages that read it: the lowering checks that an
    /// entry is a public function the program writes, and the link stage that there is one of
    /// them and that its signature is `() -> Unit` ([ADR-0021]).
    ///
    /// [ADR-0021]: ../../docs/adr/0021-translation-units.md
    pub entry: bool,
}

impl Attributes {
    /// Reads the attribute of a name into what it means.
    ///
    /// Returns whether the language has an attribute of that name: a caller that is given
    /// `false` is holding a name that the module wrote and nothing knows.
    pub fn insert(&mut self, name: &Name) -> bool {
        match name.as_str() {
            "builtin" => self.builtin = true,
            "extern" => self.external = true,
            "entry" => self.entry = true,
            _ => return false,
        }

        true
    }

    /// Whether the declaration already carries the attribute of that name.
    ///
    /// A caller that reads the attributes of a declaration asks this before
    /// [`insert`](Self::insert): an attribute written twice means what it means written once,
    /// so the second writing is what a reader is told about rather than a thing to record.
    pub fn contains(&self, name: &Name) -> bool {
        match name.as_str() {
            "builtin" => self.builtin,
            "extern" => self.external,
            "entry" => self.entry,
            _ => false,
        }
    }

    /// Whether the declaration carries no attribute at all.
    pub fn is_none(&self) -> bool {
        !self.builtin && !self.external && !self.entry
    }
}

/// What a module says about itself as a whole: the attributes its preamble carries.
///
/// A module's attributes are not the attributes of an entity of it. A declaration says what
/// the declaration is --- a builtin, an external one --- and a module says what the module is,
/// which today is only whether it takes the prelude of its project ([ADR-0011]).
///
/// The attributes a module has are the ones the language has for a module; a name that is not
/// one of them is a mistake of the module, and the HIR has nowhere to put it, which is what the
/// lowering of a preamble reports.
///
/// [ADR-0011]: ../../docs/adr/0011-module-prelude.md
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModuleAttributes {
    /// `#[no-prelude]`: the module is read without the prelude of its project, and the names
    /// of the prelude are not names of this module.
    pub no_prelude: bool,
}

impl ModuleAttributes {
    /// Reads the attribute of a name into what it means.
    ///
    /// Returns whether the language has an attribute of that name: a caller that is given
    /// `false` is holding a name that the module wrote and nothing knows.
    pub fn insert(&mut self, name: &Name) -> bool {
        match name.as_str() {
            "no-prelude" => self.no_prelude = true,
            _ => return false,
        }

        true
    }

    /// Whether the module already carries the attribute of that name.
    ///
    /// A caller that reads the attributes of a preamble asks this before
    /// [`insert`](Self::insert): an attribute written twice means what it means written once,
    /// so the second writing is what a reader is told about rather than a thing to record.
    pub fn contains(&self, name: &Name) -> bool {
        match name.as_str() {
            "no-prelude" => self.no_prelude,
            _ => false,
        }
    }

    /// Whether the module carries no attribute at all.
    pub fn is_none(&self) -> bool {
        !self.no_prelude
    }
}

/// The signature of a function: what a caller has to know about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signature {
    /// The parameters, in the order they are declared.
    pub params: Vec<ParamData>,
    /// The type of the result, which a public function declares and a private one may leave out.
    pub ret: Option<TypeRef>,
}

impl Signature {
    /// Resolves the anchors the paths of this signature left unresolved.
    ///
    /// Every type of a signature is read where a type belongs: the names it is made of are
    /// looked for in the type namespace of the module.
    pub(crate) fn resolve(&mut self, scope: &LocalScope) {
        for param in &mut self.params {
            if let Some(ty) = &mut param.ty {
                ty.resolve(scope);
            }
        }
        if let Some(ret) = &mut self.ret {
            ret.resolve(scope);
        }
    }
}

/// One parameter of a function, as the function's signature says it: the type.
///
/// What a caller reads of a parameter is its type, and nothing else. What the parameter binds
/// is the pattern of the body, and the body is where the pattern lives: a pattern is a thing
/// a body declares entities in, and a complex one holds them as ids of the arena of that body,
/// which nothing of an item tree may hold ([ADR-0010]).
///
/// A signature and a body line up by position: the parameter at a position is the pattern the
/// body binds the argument with at that position.
///
/// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamData {
    /// The type as written, if it was written.
    pub ty: Option<TypeRef>,
}

/// What a module-level function is to everything that is not its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the function is visible.
    pub visibility: Visibility,
    /// The signature a caller reads.
    pub signature: Signature,
}

/// One parameter of a data type: the name it is written under and the kind it stands for.
///
/// An omitted kind is `Type`, which is what [`Kind::default`] is. The kind is lexical and
/// ground: it is written where the parameter is declared, and a field type is checked against
/// it ([ADR-0034]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeParameterData {
    /// The name the parameter is declared under.
    pub name: Name,
    /// The kind the parameter stands for.
    pub kind: Kind,
}

/// One field of a data type or of a constructor.
///
/// A field is named when it declares a label, and positional when it does not. A positional
/// field is reachable only by a pattern; a named field is also a label, total or not, and its
/// selector is a value of the data type when the label is total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldData {
    /// The label the field is declared under; `None` when it is positional.
    pub label: Option<Name>,
    /// The type as written.
    pub ty: TypeRef,
}

/// One constructor of a data type: its name, how far it is visible, and its own fields.
///
/// The fields are the ones written in the constructor's parentheses. The full fields of the
/// constructor are the header fields of the data type followed by these, which is the arity
/// a caller constructs and matches it by ([ADR-0035]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorData {
    /// The name of the constructor.
    pub name: Name,
    /// How far the constructor is visible, which is never wider than its data type.
    pub visibility: Visibility,
    /// The fields written in the constructor's own parentheses, in order.
    pub fields: Vec<FieldData>,
    /// Whether the constructor is the primary one: the one whose name is the type's name,
    /// and the one that is also a value name of the module.
    pub primary: bool,
}

/// What a data type is to everything that is not its declaration.
///
/// A data type is a list of header fields and a list of constructors in the order they are
/// written. A short-form declaration has one generated primary constructor and no header
/// fields; a header-form declaration has both. The full fields of a constructor are the
/// header fields followed by the constructor's own fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdtData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the data type is visible.
    pub visibility: Visibility,
    /// The parameters the data type is applied to, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The header fields, in the order they are written.
    pub fields: Vec<FieldData>,
    /// The constructors, in the order they are written.
    pub constructors: Vec<ConstructorData>,
    /// Whether the type is open outside its module: it has a private constructor that the
    /// public surface does not cover, so a match on it outside the module needs a wildcard.
    pub open: bool,
    /// Whether the type exposes the generated type pattern `T(...)`: it is public, has exactly
    /// one constructor, that constructor is private, and the type's name is cased.
    pub type_pattern: bool,
}

impl AdtData {
    /// Resolves the anchors the paths of this data left unresolved.
    ///
    /// A field type is read where a type belongs: the name of a parameter of the data is a type
    /// variable of it, and every other name is looked for in the type namespace of the module.
    /// The owner of a type variable is the data type itself, and the index is the position of
    /// the parameter in its declaration ([ADR-0034], [ADR-0038]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn resolve(&mut self, module: ModuleId, adt: AdtLoc, scope: &LocalScope) {
        let owner = EntityLoc {
            module,
            item: ItemLoc::Adt(adt),
        };
        let vars: Vec<(Name, TypeVarId)> = self
            .parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let var = TypeVarId {
                    owner: crate::type_ref::TypeVarOwner::Entity(owner.clone()),
                    index: index as u32,
                };

                (parameter.name.clone(), var)
            })
            .collect();

        for field in &mut self.fields {
            field.ty.resolve_with(scope, &vars);
        }

        for constructor in &mut self.constructors {
            for field in &mut constructor.fields {
                field.ty.resolve_with(scope, &vars);
            }
        }
    }

    /// How many parameters the data type takes.
    pub fn arity(&self) -> usize {
        self.parameters.len()
    }
}

/// What a type alias is: its parameters and the type it stands for.
///
/// An alias is transparent: the type that names it is the type it stands for, and the alias is
/// expanded where the type is resolved ([ADR-0034], [ADR-0041]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
/// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AliasData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the alias is visible.
    pub visibility: Visibility,
    /// The parameters the alias is applied to, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The type the alias stands for.
    pub ty: Option<TypeRef>,
}

impl AliasData {
    /// Resolves the anchors the right side of the alias left unresolved.
    ///
    /// The parameters of the alias are the type variables of its body, the way the parameters of
    /// a data type are ([ADR-0034], [ADR-0038]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn resolve(&mut self, module: ModuleId, alias: AliasLoc, scope: &LocalScope) {
        let owner = EntityLoc {
            module,
            item: ItemLoc::Alias(alias),
        };
        let vars: Vec<(Name, TypeVarId)> = self
            .parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let var = TypeVarId {
                    owner: crate::type_ref::TypeVarOwner::Entity(owner.clone()),
                    index: index as u32,
                };

                (parameter.name.clone(), var)
            })
            .collect();

        if let Some(ty) = &mut self.ty {
            ty.resolve_with(scope, &vars);
        }
    }

    /// How many parameters the alias takes.
    pub fn arity(&self) -> usize {
        self.parameters.len()
    }
}

/// What a module-level constant is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the constant is visible.
    pub visibility: Visibility,
    /// The type of the constant, as written.
    pub ty: Option<TypeRef>,
}

/// What an `impl` is: the type class it implements and the type it implements it for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplData {
    /// The type class, as written.
    pub ty_class: Option<TypeRef>,
    /// The type, as written.
    pub ty: Option<TypeRef>,
}

/// What a `use` brings into the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UseData {
    /// The path as written.
    pub path: PlainPathId,
    /// The name the import is declared under, if the path is not the name.
    pub alias: Option<Name>,
    /// How far the imported name is visible.
    pub visibility: Visibility,
}

for_each_item_kind!(define_entity_data);

impl EntityData {
    /// How far the entity is visible, if its kind has a visibility of its own.
    pub fn visibility(&self) -> Option<Visibility> {
        match self {
            Self::Function(data) => Some(data.visibility),
            Self::Adt(data) => Some(data.visibility),
            Self::Alias(data) => Some(data.visibility),
            Self::Const(data) => Some(data.visibility),
            Self::Use(data) => Some(data.visibility),
            Self::Impl(_) => None,
        }
    }

    /// The attributes of the entity, if its kind has attributes of its own.
    pub fn attributes(&self) -> Option<&Attributes> {
        match self {
            Self::Function(data) => Some(&data.attributes),
            Self::Adt(data) => Some(&data.attributes),
            Self::Alias(data) => Some(&data.attributes),
            Self::Const(data) => Some(&data.attributes),
            // An `impl` carries no attributes: the language writes them in front of a
            // declaration, and an `impl` has no declaration of its own yet.
            Self::Impl(_) => None,
            // A `use` carries no attributes of its own for the same reason.
            Self::Use(_) => None,
        }
    }

    /// Resolves the anchors the paths of this data left unresolved.
    ///
    /// The paths a kind of entity holds are read where the language writes them: a constant
    /// and an `impl` name types, and a `use` names an import, which is a path of the import
    /// table rather than a path in a namespace of the module.
    pub(crate) fn resolve(&mut self, module: ModuleId, item: &ItemLoc, scope: &LocalScope) {
        match self {
            Self::Function(data) => data.signature.resolve(scope),
            Self::Adt(data) => {
                if let Ok(adt) = AdtLoc::try_from(item.clone()) {
                    data.resolve(module, adt, scope);
                }
            },
            Self::Alias(data) => {
                if let Ok(alias) = AliasLoc::try_from(item.clone()) {
                    data.resolve(module, alias, scope);
                }
            },
            Self::Const(data) => {
                if let Some(ty) = &mut data.ty {
                    ty.resolve(scope);
                }
            },
            Self::Impl(data) => {
                if let Some(ty_class) = &mut data.ty_class {
                    ty_class.resolve(scope);
                }
                if let Some(ty) = &mut data.ty {
                    ty.resolve(scope);
                }
            },
            // A data type writes no type of its own yet, and an import names its target by a
            // path, not by the HIR's own resolution.
            Self::Use(_) => {},
        }
    }
}

#[cfg(test)]
mod tests {
    use mlkc_vfs::FileId;

    use super::{
        Attributes, EntityData, FunctionData, ImplData, LocalScope, ModuleAttributes, Name,
        ParamData, Signature, Visibility,
    };
    use crate::{
        id::{AdtLoc, EntityLoc, ItemLoc, ItemLocData, ModuleId},
        path::{PathAnchor, PathData},
        type_ref::TypeRef,
    };

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    fn adt(name: &str) -> EntityLoc {
        EntityLoc {
            module: module(),
            item: ItemLoc::Adt(AdtLoc(ItemLocData {
                name: Some(Name::new(name)),
                disambiguator: 0,
            })),
        }
    }

    #[test]
    fn a_signature_resolves_its_anchors() {
        let mut scope = LocalScope::default();
        scope.declare(Name::new("T"), crate::def_map::LocalTarget::Item(adt("T")));

        let mut data = FunctionData {
            attributes: Attributes::default(),
            visibility: Visibility::Public,
            signature: Signature {
                params: vec![ParamData {
                    ty: Some(TypeRef::Path(PathData::ident(
                        Name::new("T"),
                        PathAnchor::Unresolved,
                    ))),
                }],
                ret: Some(TypeRef::Infer),
            },
        };
        data.signature.resolve(&scope);

        assert_eq!(
            data.signature.params[0].ty,
            Some(TypeRef::Path(PathData::ident(
                Name::new("T"),
                PathAnchor::Item(adt("T")),
            ))),
        );
    }

    #[test]
    fn the_visibility_of_an_impl_is_not_a_thing() {
        let data = EntityData::Impl(ImplData {
            ty_class: None,
            ty: None,
        });

        assert_eq!(data.visibility(), None);
        assert_eq!(data.kind().as_str(), "Impl");
    }

    #[test]
    fn a_default_visibility_is_private() {
        assert_eq!(Visibility::default(), Visibility::Private);
        assert!(!Visibility::Private.is_public());
        assert!(Visibility::Public.is_public());
    }

    #[test]
    fn the_attributes_the_language_has_are_the_ones_it_reads() {
        let mut attributes = Attributes::default();
        assert!(attributes.is_none());

        assert!(attributes.insert(&Name::new("builtin")));
        assert!(attributes.insert(&Name::new("extern")));
        assert!(attributes.insert(&Name::new("entry")));
        // A name the language has no attribute for is what a reader reports rather than what
        // the HIR holds somewhere.
        assert!(!attributes.insert(&Name::new("biultin")));

        assert!(attributes.builtin);
        assert!(attributes.external);
        assert!(attributes.entry);
        assert!(!attributes.is_none());

        // What is already read is what a reading of it again finds: an attribute written
        // twice adds nothing to a declaration, and the two questions agree about which names
        // the language has.
        assert!(attributes.contains(&Name::new("builtin")));
        assert!(attributes.contains(&Name::new("extern")));
        assert!(attributes.contains(&Name::new("entry")));
        assert!(!attributes.contains(&Name::new("biultin")));
        assert!(!Attributes::default().contains(&Name::new("builtin")));
    }

    #[test]
    fn the_attributes_a_module_has_are_the_ones_the_language_reads_for_a_module() {
        let mut attributes = ModuleAttributes::default();
        assert!(attributes.is_none());

        // A declaration's attribute is not a module's: a module does not become a builtin by
        // being written with `#[builtin]`, and the name is what a caller is told about.
        assert!(!attributes.insert(&Name::new("builtin")));
        assert!(attributes.insert(&Name::new("no-prelude")));

        assert!(attributes.no_prelude);
        assert!(!attributes.is_none());
        assert!(attributes.contains(&Name::new("no-prelude")));
    }
}
