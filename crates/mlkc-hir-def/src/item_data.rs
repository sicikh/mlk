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
    id::{
        AdtLoc, AliasLoc, ClassLoc, EntityLoc, FunctionLoc, ImplLoc, ItemKind, ItemLoc, MemberLoc,
        MemberOwner, ModuleId,
    },
    kind::Kind,
    macros::{define_entity_data, for_each_item_kind},
    name::Name,
    path::{PathAnchor, PlainPathId},
    type_ref::{TypeRef, TypeVarId, TypeVarOwner},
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
    /// `#[expect]`: the function declares a name a platform program implements.
    ///
    /// The declaration is an ordinary signature of its module: a caller checks against it and
    /// never needs to know which implementation a program selected.
    pub expect: bool,
    /// `#[actual]`: the function implements an `#[expect]` declaration of its project.
    ///
    /// The body is compiled like any other body, and a call of the expected function is lowered
    /// to a call of this one. The pairing is a value of the project, not of the text, so a
    /// platform is chosen by which modules a host records rather than by configuring a parse.
    pub actual: bool,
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
            "expect" => self.expect = true,
            "actual" => self.actual = true,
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
            "expect" => self.expect,
            "actual" => self.actual,
            _ => false,
        }
    }

    /// Whether the declaration carries no attribute at all.
    pub fn is_none(&self) -> bool {
        !self.builtin && !self.external && !self.entry && !self.expect && !self.actual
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
        let vars = Vec::new();

        self.resolve_with(scope, &vars);
    }

    /// Resolves the signature with the type variables of the entity it is written in.
    pub(crate) fn resolve_with(&mut self, scope: &LocalScope, vars: &[(Name, TypeVarId)]) {
        for param in &mut self.params {
            if let Some(ty) = &mut param.ty {
                ty.resolve_with(scope, vars);
            }
        }
        if let Some(ret) = &mut self.ret {
            ret.resolve_with(scope, vars);
        }
    }

    /// Anchors the names of the signature that name an entity the enclosing body declares.
    pub(crate) fn anchor_locals(&mut self, locals: &[(Name, PathAnchor)]) {
        for param in &mut self.params {
            if let Some(ty) = &mut param.ty {
                ty.anchor_locals(locals);
            }
        }

        if let Some(ret) = &mut self.ret {
            ret.anchor_locals(locals);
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FunctionData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the function is visible.
    pub visibility: Visibility,
    /// The signature a caller reads.
    pub signature: Signature,
    /// Whether the declaration writes a body.
    ///
    /// A class method with a body is a default an impl may omit, and an impl method without one
    /// is not a method ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub has_body: bool,
    /// The type parameters the function is applied to, in the order they are declared.
    pub type_parameters: Vec<TypeParameterData>,
    /// The constraints the function binds, which a call of it discharges.
    pub constraints: ConstraintListData,
}

impl FunctionData {
    /// Resolves the anchors the types of the declaration left unresolved.
    ///
    /// The type parameters of the function are type variables of it, so they are in scope in the
    /// signature and in the constraints, and no other name is ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn resolve(&mut self, module: ModuleId, function: FunctionLoc, scope: &LocalScope) {
        let owner = EntityLoc {
            module,
            item: ItemLoc::Function(function),
        };
        let vars = vars_of(&self.type_parameters, TypeVarOwner::Entity(owner));

        self.signature.resolve_with(scope, &vars);
        self.constraints.resolve(scope, &vars);
    }

    /// Resolves the declaration as a member of a class or an impl.
    ///
    /// The type parameters of the member are its own; the parameters of the class or of the
    /// impl are the ones `outer` holds, and a member may name both ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn resolve_member(
        &mut self,
        scope: &LocalScope,
        outer: &[(Name, TypeVarId)],
        member: &MemberLoc,
    ) {
        let own = vars_of(&self.type_parameters, TypeVarOwner::Member(member.clone()));
        let mut vars = own;
        vars.extend_from_slice(outer);

        self.signature.resolve_with(scope, &vars);
        self.constraints.resolve(scope, &vars);
    }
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
    /// The impls the declaration derives ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    pub derives: Vec<DeriveData>,
}

/// One impl a data declaration derives ([ADR-0039]).
///
/// The clause is read into the data declaration; the impl itself is generated by the pass
/// that knows the classes of the language, and is an ordinary named impl.
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeriveData {
    /// How far the derived impl is visible.
    pub visibility: Visibility,
    /// The name the derived impl is written under.
    pub name: Name,
    /// The class the impl is for, as written.
    pub class: TypeRef,
    /// The per-type binders the clause writes.
    pub constraints: ConstraintListData,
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

        for derive in &mut self.derives {
            derive.class.resolve_with(scope, &vars);
            derive.constraints.resolve(scope, &vars);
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

/// The constraints a function or an impl binds between its type parameters and its values.
///
/// A binder names one dictionary; an equation ascribes an associated type of a binder in the
/// same block, and adds no entry of its own ([ADR-0036], [ADR-0037]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConstraintListData {
    /// The binders, in the order they are written.
    pub binders: Vec<ConstraintData>,
    /// The equations, in the order they are written.
    pub equations: Vec<ConstraintEquationData>,
}

impl ConstraintListData {
    /// Resolves the types of the constraints with the type variables in scope where they are
    /// written.
    pub(crate) fn resolve(&mut self, scope: &LocalScope, vars: &[(Name, TypeVarId)]) {
        for binder in &mut self.binders {
            binder.ty.resolve_with(scope, vars);
        }

        for equation in &mut self.equations {
            equation.lhs.resolve_with(scope, vars);
            equation.rhs.resolve_with(scope, vars);
        }
    }

    /// Anchors the names of the constraints that name an entity the enclosing body declares.
    pub(crate) fn anchor_locals(&mut self, locals: &[(Name, PathAnchor)]) {
        for binder in &mut self.binders {
            binder.ty.anchor_locals(locals);
        }

        for equation in &mut self.equations {
            equation.lhs.anchor_locals(locals);
            equation.rhs.anchor_locals(locals);
        }
    }
}

/// One constraint binder: the name a dictionary is passed under, and the class it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintData {
    /// The name the binder is written under.
    pub name: Name,
    /// The class application the binder is a dictionary of.
    pub ty: TypeRef,
    /// The type parameter the binder hides, when it is written as an `impl` argument.
    ///
    /// An `impl` parameter is sugar for a hidden type parameter and a binder: the binder's
    /// name is the parameter's name, and the hidden parameter takes the kind of the class's
    /// first parameter, which only the resolved class can say ([ADR-0036] §8.2).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub implicit: Option<usize>,
}

/// One equation ascribing an associated type of a binder of the same block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintEquationData {
    /// The projection the equation is about.
    pub lhs: TypeRef,
    /// The type the projection reduces to.
    pub rhs: TypeRef,
}

/// What a class is to everything that is not the bodies of its members.
///
/// A class is a namespace of members: associated types, transparent aliases, and methods.
/// Its parameters are the ones it is applied to, and each superclass is one dictionary field
/// of every dictionary of the class ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the class is visible.
    pub visibility: Visibility,
    /// The parameters the class is applied to, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The classes the class entails, in the order they are written.
    pub superclasses: Vec<TypeRef>,
    /// The members, in the order they are written.
    pub members: Vec<ClassMemberData>,
    /// The members an impl must provide, when the class declares a formula.
    pub required: Option<RequiredFormulaData>,
}

impl ClassData {
    /// Resolves the anchors the declaration left unresolved.
    ///
    /// The parameters of the class are its type variables, and a member sees them and its own
    /// ([ADR-0036], [ADR-0038]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn resolve(&mut self, module: ModuleId, class: ClassLoc, scope: &LocalScope) {
        let owner = EntityLoc {
            module,
            item: class,
        };
        let outer = vars_of(
            &self.parameters,
            TypeVarOwner::Entity(EntityLoc::from(owner.clone())),
        );

        for superclass in &mut self.superclasses {
            superclass.resolve_with(scope, &outer);
        }

        for member in &mut self.members {
            let member_loc = MemberLoc::with_disambiguator(
                MemberOwner::Class(owner.clone()),
                member.name.clone(),
                member.disambiguator,
            );

            match &mut member.data {
                ClassMember::Assoc(assoc) => {
                    assoc.resolve(scope, &outer, &member_loc);
                },
                ClassMember::Function(function) => {
                    function.resolve_member(scope, &outer, &member_loc);
                },
            }
        }
    }
}

/// One member of a class: an associated type or a method.
///
/// The owner of the member is the class, so the member's stable name is the class it belongs
/// to, the name it is written under, and its disambiguator ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassMemberData {
    /// The name the member is declared under.
    pub name: Name,
    /// Which member of this name this is, counted from the start of the declaration.
    pub disambiguator: u32,
    /// What the member declares.
    pub data: ClassMember,
}

/// What a member of a class declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassMember {
    /// An associated type or a transparent class alias.
    Assoc(AssocData),
    /// A required method or a method with a default body.
    Function(FunctionData),
}

/// An associated type of a class, or the transparent alias under its namespace.
///
/// `ty` is `None` for an associated type, whose equation an impl provides, and `Some` for
/// a class alias, which is transparent and carries no dictionary field ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssocData {
    /// The associated type's own binders, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The type the alias stands for, or `None` for an associated type.
    pub ty: Option<TypeRef>,
}

impl AssocData {
    /// Resolves the equation with the class's parameters and the associated type's own binders.
    fn resolve(&mut self, scope: &LocalScope, outer: &[(Name, TypeVarId)], member: &MemberLoc) {
        let own = vars_of(&self.parameters, TypeVarOwner::Member(member.clone()));
        let mut vars = own;
        vars.extend_from_slice(outer);

        if let Some(ty) = &mut self.ty {
            ty.resolve_with(scope, &vars);
        }
    }
}

/// A formula over the members of a class, as the `required` declaration writes it.
///
/// `,` is conjunction and binds tighter than `|`, which is disjunction ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequiredFormulaData {
    /// A member by its name.
    Name(Name),
    /// Both of the formulas hold.
    And(Box<Self>, Box<Self>),
    /// One of the formulas holds.
    Or(Box<Self>, Box<Self>),
}

/// What an `impl` is: a named dictionary for a head, or an alias of one ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImplData {
    /// What the declaration says about itself.
    pub attributes: Attributes,
    /// How far the impl is visible.
    pub visibility: Visibility,
    /// Whether the impl is explicit: a universal dictionary search never offers.
    pub explicit: bool,
    /// Whether the compiler generated the impl from a `deriving` clause ([ADR-0039]).
    ///
    /// A derived impl is an ordinary named searched impl; its members are generated from the
    /// data declaration rather than written, so the conformance check runs after the deriving
    /// pass, not on the surface the clause leaves.
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    pub derived: bool,
    /// The type parameters of the impl, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The constraints the impl binds for its head.
    pub constraints: ConstraintListData,
    /// The head, as written: the class application the impl is a dictionary of.
    pub head: Option<TypeRef>,
    /// The members the impl declares, or the entry it is another name for.
    pub body: ImplBodyData,
}

impl ImplData {
    /// Resolves the anchors the declaration left unresolved.
    ///
    /// The parameters of the impl are its type variables, and they are in scope in the
    /// constraints, in the head, and in the members ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn resolve(
        &mut self,
        module: ModuleId,
        implementation: ImplLoc,
        scope: &LocalScope,
    ) {
        let owner = EntityLoc {
            module,
            item: implementation,
        };
        let outer = vars_of(
            &self.parameters,
            TypeVarOwner::Entity(EntityLoc::from(owner.clone())),
        );

        self.constraints.resolve(scope, &outer);

        if let Some(head) = &mut self.head {
            head.resolve_with(scope, &outer);
        }

        match &mut self.body {
            ImplBodyData::Members(members) => {
                for member in members {
                    let member_loc = MemberLoc::with_disambiguator(
                        MemberOwner::Impl(owner.clone()),
                        member.name.clone(),
                        member.disambiguator,
                    );

                    match &mut member.data {
                        ImplMember::Assoc(assoc) => {
                            assoc.resolve(scope, &outer, &member_loc);
                        },
                        ImplMember::Function(function) => {
                            function.resolve_member(scope, &outer, &member_loc);
                        },
                    }
                }
            },
            ImplBodyData::Entry(entry) => {
                entry.resolve(scope, &outer);
            },
        }
    }
}

/// The body of an impl: the members it declares, or the entry it is another name for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImplBodyData {
    /// The members the impl declares.
    Members(Vec<ImplMemberData>),
    /// The entry the impl is another name for.
    Entry(EntryData),
}

impl Default for ImplBodyData {
    fn default() -> Self {
        Self::Members(Vec::new())
    }
}

/// One member of an impl: an associated-type equation or a method with its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplMemberData {
    /// The name the member is declared under.
    pub name: Name,
    /// Which member of this name this is, counted from the start of the declaration.
    pub disambiguator: u32,
    /// What the member declares.
    pub data: ImplMember,
}

/// What a member of an impl declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImplMember {
    /// The equation of an associated type.
    Assoc(AssocData),
    /// The method the impl provides.
    Function(FunctionData),
}

/// A dictionary expression: the name of an impl or of a binder, the type arguments it is
/// applied to, and the dictionaries its own context takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryData {
    /// The name of the impl or of the binder.
    pub name: Name,
    /// The type arguments the entry is applied to.
    pub type_args: Vec<TypeRef>,
    /// The dictionaries the entry supplies for its own context.
    pub dictionaries: Vec<DictionaryEntryData>,
}

impl EntryData {
    /// Resolves the types the entry writes.
    pub(crate) fn resolve(&mut self, scope: &LocalScope, vars: &[(Name, TypeVarId)]) {
        for ty in &mut self.type_args {
            ty.resolve_with(scope, vars);
        }

        for dictionary in &mut self.dictionaries {
            dictionary.resolve(scope, vars);
        }
    }

    /// Anchors the names of the entry that name an entity the enclosing body declares.
    pub(crate) fn anchor_locals(&mut self, locals: &[(Name, PathAnchor)]) {
        for ty in &mut self.type_args {
            ty.anchor_locals(locals);
        }

        for dictionary in &mut self.dictionaries {
            dictionary.anchor_locals(locals);
        }
    }
}

/// One dictionary of a list a call or an entry supplies: an entry, or an entry filling a named
/// binder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictionaryEntryData {
    /// An entry for the next binder in declaration order.
    Plain(EntryData),
    /// An entry for the named binder.
    Named {
        /// The binder the entry fills.
        binder: Name,
        /// The entry that fills it.
        entry: EntryData,
    },
}

impl DictionaryEntryData {
    /// Resolves the types the entry writes.
    pub(crate) fn resolve(&mut self, scope: &LocalScope, vars: &[(Name, TypeVarId)]) {
        match self {
            Self::Plain(entry) => entry.resolve(scope, vars),
            Self::Named { entry, .. } => entry.resolve(scope, vars),
        }
    }

    /// Anchors the names of the entry that name an entity the enclosing body declares.
    pub(crate) fn anchor_locals(&mut self, locals: &[(Name, PathAnchor)]) {
        match self {
            Self::Plain(entry) => entry.anchor_locals(locals),
            Self::Named { entry, .. } => entry.anchor_locals(locals),
        }
    }
}

/// The type variables of `parameters`, owned by `owner`.
fn vars_of(parameters: &[TypeParameterData], owner: TypeVarOwner) -> Vec<(Name, TypeVarId)> {
    parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let var = TypeVarId {
                owner: owner.clone(),
                index: index as u32,
            };

            (parameter.name.clone(), var)
        })
        .collect()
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
            Self::Class(data) => Some(data.visibility),
            Self::Const(data) => Some(data.visibility),
            Self::Use(data) => Some(data.visibility),
            Self::Impl(data) => Some(data.visibility),
        }
    }

    /// The attributes of the entity, if its kind has attributes of its own.
    pub fn attributes(&self) -> Option<&Attributes> {
        match self {
            Self::Function(data) => Some(&data.attributes),
            Self::Adt(data) => Some(&data.attributes),
            Self::Alias(data) => Some(&data.attributes),
            Self::Class(data) => Some(&data.attributes),
            Self::Const(data) => Some(&data.attributes),
            Self::Impl(data) => Some(&data.attributes),
            // A `use` carries no attributes of its own: the language writes them in front of
            // a declaration, and an import has no declaration of its own.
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
            Self::Function(data) => {
                if let Ok(function) = FunctionLoc::try_from(item.clone()) {
                    data.resolve(module, function, scope);
                }
            },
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
            Self::Class(data) => {
                if let Ok(class) = ClassLoc::try_from(item.clone()) {
                    data.resolve(module, class, scope);
                }
            },
            Self::Const(data) => {
                if let Some(ty) = &mut data.ty {
                    ty.resolve(scope);
                }
            },
            Self::Impl(data) => {
                if let Ok(implementation) = ImplLoc::try_from(item.clone()) {
                    data.resolve(module, implementation, scope);
                }
            },
            // An import names its target by a path, not by the HIR's own resolution.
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
            ..FunctionData::default()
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
    fn an_impl_is_visible_as_its_declaration_says() {
        let data = EntityData::Impl(ImplData::default());

        assert_eq!(data.visibility(), Some(Visibility::Private));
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
