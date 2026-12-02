//! The resolved shape of one class: its parameters, its superclasses, its associated types,
//! and its methods ([ADR-0036], [ADR-0038]).
//!
//! A class is not a type: a class application is a constraint, and the shape here is what a
//! constraint checker matches a goal against. The parameters of the class are held as
//! [`Ty::Param`]s of the class entity, and an associated type's own binders as parameters of the
//! member, so a member type reads as it was written and a use substitutes it.
//!
//! [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md

use mlkc_hir_def::{AssocLoc, ClassLoc, EntityLoc, Kind, MemberLoc, Name};

use crate::ty::Ty;

/// A class applied to its arguments: what a constraint, a superclass, or an impl head names.
///
/// A class application is not a [`Ty`]: constraints are their own layer, and a class is neither
/// a type nor a value ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassApplication {
    /// The class the application is of.
    class: EntityLoc<ClassLoc>,
    /// The arguments, in the order the class declares its parameters.
    args: Vec<Ty>,
}

impl ClassApplication {
    /// A class applied to its arguments.
    pub fn new(class: EntityLoc<ClassLoc>, args: Vec<Ty>) -> Self {
        Self { class, args }
    }

    /// The class the application is of.
    pub fn class(&self) -> &EntityLoc<ClassLoc> {
        &self.class
    }

    /// The arguments, in the order the class declares its parameters.
    pub fn args(&self) -> &[Ty] {
        &self.args
    }

    /// The application with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_args(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            class: self.class.clone(),
            args: self.args.iter().map(f).collect(),
        }
    }
}

/// An associated-type equation a constraint block ascribes to one of its binders ([ADR-0036]).
///
/// The equation is a given: inside the body the projection reduces to the ascribed type, and
/// a caller must supply an impl with the same equation. It never selects an impl; the impl is
/// chosen by the binder's class application. The `parameters` are the ascription's own binders,
/// and `own` is the projection's own arguments, after the subject's class arguments.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintEquation {
    /// The class application the equation ascribes the associated type of.
    subject: ClassApplication,
    /// The associated type the projection names.
    assoc: EntityLoc<AssocLoc>,
    /// The ascription's own binders, as parameters of the owner.
    parameters: Vec<Ty>,
    /// The projection's own arguments.
    own: Vec<Ty>,
    /// The type the projection reduces to.
    ty: Ty,
}

impl ConstraintEquation {
    /// An associated-type equation of a constraint block.
    pub fn new(
        subject: ClassApplication,
        assoc: EntityLoc<AssocLoc>,
        parameters: Vec<Ty>,
        own: Vec<Ty>,
        ty: Ty,
    ) -> Self {
        Self {
            subject,
            assoc,
            parameters,
            own,
            ty,
        }
    }

    /// The class application the equation ascribes the associated type of.
    pub fn subject(&self) -> &ClassApplication {
        &self.subject
    }

    /// The associated type the projection names.
    pub fn assoc(&self) -> &EntityLoc<AssocLoc> {
        &self.assoc
    }

    /// The ascription's own binders, as parameters of the owner.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The projection's own arguments.
    pub fn own(&self) -> &[Ty] {
        &self.own
    }

    /// The type the projection reduces to.
    pub fn ty(&self) -> &Ty {
        &self.ty
    }

    /// The equation with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            subject: self.subject.map_args(&mut *f),
            assoc: self.assoc.clone(),
            parameters: self.parameters.iter().map(&mut *f).collect(),
            own: self.own.iter().map(&mut *f).collect(),
            ty: f(&self.ty),
        }
    }
}

/// An associated type of a class, or the transparent alias the class's namespace gives a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssocType {
    /// The associated type itself.
    assoc: EntityLoc<AssocLoc>,
    /// The associated type's own binders, as parameters of the member.
    parameters: Vec<Ty>,
    /// The kinds of the own binders, in the order they are declared.
    parameter_kinds: Vec<Kind>,
    /// The type the alias stands for; `None` for an associated type, whose equation an impl
    /// provides ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    body: Option<Ty>,
    /// The kind of the projection once the own binders are applied.
    kind: Kind,
}

impl AssocType {
    /// The shape of an associated type or of a class alias.
    pub fn new(
        assoc: EntityLoc<AssocLoc>,
        parameters: Vec<Ty>,
        parameter_kinds: Vec<Kind>,
        body: Option<Ty>,
        kind: Kind,
    ) -> Self {
        Self {
            assoc,
            parameters,
            parameter_kinds,
            body,
            kind,
        }
    }

    /// The associated type itself.
    pub fn assoc(&self) -> &EntityLoc<AssocLoc> {
        &self.assoc
    }

    /// The associated type's own binders, as parameters of the member.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The kinds of the own binders, in the order they are declared.
    pub fn parameter_kinds(&self) -> &[Kind] {
        &self.parameter_kinds
    }

    /// The type of a class alias, or `None` for an associated type.
    pub fn body(&self) -> Option<&Ty> {
        self.body.as_ref()
    }

    /// The kind of the projection once the own binders are applied: `Type` for an associated
    /// type, and the kind of the body for a class alias.
    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    /// The associated type with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            assoc: self.assoc.clone(),
            parameters: self.parameters.iter().map(&mut *f).collect(),
            parameter_kinds: self.parameter_kinds.clone(),
            body: self.body.as_ref().map(&mut *f),
            kind: self.kind.clone(),
        }
    }
}

/// One method of a class: its type, and whether the class gives it a default body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassMethodType {
    /// The member the method is.
    member: MemberLoc,
    /// The type of the method, with the class's parameters and the member's own.
    ty: Ty,
    /// Whether the class declares a default body, which an impl may omit.
    has_default: bool,
}

impl ClassMethodType {
    /// The type of a class method.
    pub fn new(member: MemberLoc, ty: Ty, has_default: bool) -> Self {
        Self {
            member,
            ty,
            has_default,
        }
    }

    /// The member the method is.
    pub fn member(&self) -> &MemberLoc {
        &self.member
    }

    /// The type of the method.
    pub fn ty(&self) -> &Ty {
        &self.ty
    }

    /// Whether the class declares a default body, which an impl may omit.
    pub fn has_default(&self) -> bool {
        self.has_default
    }

    /// The method with its type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            member: self.member.clone(),
            ty: f(&self.ty),
            has_default: self.has_default,
        }
    }
}

/// The lexical `required` formula of a class: which defaulted members an impl must still provide.
///
/// The formula is part of the class's signature, and changing a default body does not change it
/// ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequiredType {
    /// A method of the class, by the name the class declares it under.
    Name(Name),
    /// Both of the formulas hold.
    And(Box<Self>, Box<Self>),
    /// One of the formulas holds.
    Or(Box<Self>, Box<Self>),
}

impl std::fmt::Display for RequiredType {
    /// The formula as the declaration writes it: `eq`, `(eq | neq)`, `eq, neq`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(name) => write!(f, "{name:?}"),
            Self::And(left, right) => write!(f, "{left}, {right}"),
            Self::Or(left, right) => write!(f, "({left} | {right})"),
        }
    }
}

impl RequiredType {
    /// Whether every impl that satisfies the formula provides `member` on its own.
    ///
    /// `Name` requires that name, `And` requires what either side requires, and `Or` requires
    /// only what both sides require: an impl may satisfy one alternative instead of another.
    pub fn requires(&self, member: &MemberLoc) -> bool {
        match self {
            Self::Name(named) => named == &member.name,
            Self::And(left, right) => left.requires(member) || right.requires(member),
            Self::Or(left, right) => left.requires(member) && right.requires(member),
        }
    }
}

/// The resolved shape of one class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassType {
    /// The class the shape belongs to.
    class: EntityLoc<ClassLoc>,
    /// The parameters of the class, as parameters of its own type variables.
    parameters: Vec<Ty>,
    /// The kinds of the parameters, in the order they are declared.
    parameter_kinds: Vec<Kind>,
    /// The superclasses, in the order they are written.
    superclasses: Vec<ClassApplication>,
    /// The associated types and class aliases, in the order they are declared.
    associates: Vec<AssocType>,
    /// The methods, in the order they are declared.
    methods: Vec<ClassMethodType>,
    /// The members an impl must provide, when the class declares a formula.
    required: Option<RequiredType>,
}

impl ClassType {
    /// The resolved shape of a class.
    pub fn new(
        class: EntityLoc<ClassLoc>,
        parameters: Vec<Ty>,
        parameter_kinds: Vec<Kind>,
        superclasses: Vec<ClassApplication>,
        associates: Vec<AssocType>,
        methods: Vec<ClassMethodType>,
        required: Option<RequiredType>,
    ) -> Self {
        Self {
            class,
            parameters,
            parameter_kinds,
            superclasses,
            associates,
            methods,
            required,
        }
    }

    /// The class the shape belongs to.
    pub fn class(&self) -> &EntityLoc<ClassLoc> {
        &self.class
    }

    /// The parameters of the class, as parameters of its own type variables.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The kinds of the parameters, in the order they are declared.
    pub fn parameter_kinds(&self) -> &[Kind] {
        &self.parameter_kinds
    }

    /// The superclasses, in the order they are written.
    pub fn superclasses(&self) -> &[ClassApplication] {
        &self.superclasses
    }

    /// The associated types and class aliases, in the order they are declared.
    pub fn associates(&self) -> &[AssocType] {
        &self.associates
    }

    /// The associated type named `assoc`, if the class has one.
    pub fn assoc(&self, assoc: &EntityLoc<AssocLoc>) -> Option<&AssocType> {
        self.associates
            .iter()
            .find(|candidate| candidate.assoc() == assoc)
    }

    /// The methods, in the order they are declared.
    pub fn methods(&self) -> &[ClassMethodType] {
        &self.methods
    }

    /// The members an impl must provide, when the class declares a formula.
    pub fn required(&self) -> Option<&RequiredType> {
        self.required.as_ref()
    }

    /// The shape with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            class: self.class.clone(),
            parameters: self.parameters.iter().map(&mut *f).collect(),
            parameter_kinds: self.parameter_kinds.clone(),
            superclasses: self
                .superclasses
                .iter()
                .map(|superclass| superclass.map_args(&mut *f))
                .collect(),
            associates: self
                .associates
                .iter()
                .map(|assoc| assoc.map_types(&mut *f))
                .collect(),
            methods: self
                .methods
                .iter()
                .map(|method| method.map_types(&mut *f))
                .collect(),
            required: self.required.clone(),
        }
    }

    /// Whether an impl of the class must provide `member` on its own: it has no default, or every
    /// impl that satisfies the `required` formula provides it.
    pub fn is_required(&self, member: &MemberLoc) -> bool {
        let Some(method) = self.methods.iter().find(|method| method.member() == member) else {
            return false;
        };

        !method.has_default()
            || self
                .required
                .as_ref()
                .is_some_and(|formula| formula.requires(member))
    }

    /// Whether an impl that provides `provided` satisfies the class's `required` formula.
    ///
    /// The formula is over the defaulted members ([ADR-0036]): a method without a body is
    /// required whatever the formula says, so it counts as provided here, and the check at the
    /// impl reports it on its own. A name the class does not declare, or declares without
    /// a body, is a mistake of the formula, which the class's own check reports: it is not
    /// a demand on the impl.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn required_satisfied(&self, provided: &impl Fn(&Name) -> bool) -> bool {
        let Some(formula) = &self.required else {
            return true;
        };

        self.formula_satisfied(formula, provided)
    }

    /// The formula read with `provided` and the members without a default.
    fn formula_satisfied(&self, formula: &RequiredType, provided: &impl Fn(&Name) -> bool) -> bool {
        match formula {
            RequiredType::Name(name) => {
                match self
                    .methods
                    .iter()
                    .find(|method| method.member().name == *name)
                {
                    None => true,
                    Some(method) => !method.has_default() || provided(name),
                }
            },
            RequiredType::And(left, right) => {
                self.formula_satisfied(left, provided) && self.formula_satisfied(right, provided)
            },
            RequiredType::Or(left, right) => {
                self.formula_satisfied(left, provided) || self.formula_satisfied(right, provided)
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AssocLoc, ClassData, ClassLoc, EntityData, ItemSyntaxLoc, ItemTreeBuilder, Kind, ModuleId,
        Name, PathRoot, PlainPath, PlainPathId, Visibility,
    };
    use mlkc_vfs::FileId;

    use super::ClassApplication;

    fn class(name: &str) -> mlkc_hir_def::EntityLoc<ClassLoc> {
        let mut builder = ItemTreeBuilder::new(
            ModuleId(FileId::from_raw(0)),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
        );
        builder.declare(
            Some(Name::new(name)),
            EntityData::Class(ClassData {
                attributes: mlkc_hir_def::Attributes::default(),
                visibility: Visibility::Public,
                ..ClassData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );

        let tree = builder.finish();
        let (item, _) = tree.entities().next().expect("the class to be declared");

        mlkc_hir_def::EntityLoc {
            module: tree.module(),
            item: ClassLoc::try_from(item).expect("a class"),
        }
    }

    #[test]
    fn a_class_application_reads_as_the_class_and_its_arguments() {
        let class = class("Index");
        let application = ClassApplication::new(class.clone(), Vec::new());

        assert_eq!(application.class(), &class);
        assert!(application.args().is_empty());
    }

    #[test]
    fn an_associated_type_is_named_by_its_class() {
        let class = class("Index");
        let assoc = mlkc_hir_def::EntityLoc {
            module: class.module,
            item: AssocLoc::new(class.clone(), Name::new("Output")),
        };

        assert_eq!(assoc.item.class, class);
        assert_eq!(assoc.item.name, Name::new("Output"));
        assert!(Kind::default() == Kind::Type);
    }
}
