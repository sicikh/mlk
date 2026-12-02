//! The resolved shape of one impl: its parameters, context, head, and equations
//! ([ADR-0036], [ADR-0038]).
//!
//! An impl is a dictionary value: its shape is what goal resolution matches a goal against and
//! what an explicit entry names. The bodies of its members are not here; they belong to the
//! bodies of the module that declares it.
//!
//! [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md

use mlkc_hir_def::{AssocLoc, EntityLoc, ImplLoc, Kind};

use crate::{checked::Evidence, class_types::ClassApplication, ty::Ty};

/// The dictionary an alias impl declares: the target impl, its application, and the
/// dictionaries its context holds ([ADR-0036], [ADR-0037]).
///
/// The entry is resolved where the alias is declared, with the alias's own parameters and
/// context: what a use of the alias supplies is the alias's context, and the target's context is
/// already built here ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasTarget {
    /// The impl the entry names, which the alias's visibility rules are about.
    target: Option<EntityLoc<ImplLoc>>,
    /// The dictionary the entry names, over the alias's parameters.
    dictionary: Evidence,
}

impl AliasTarget {
    /// The resolved dictionary an alias declares, and the impl its entry names.
    pub fn new(target: Option<EntityLoc<ImplLoc>>, dictionary: Evidence) -> Self {
        Self { target, dictionary }
    }

    /// The impl the entry names, where it names one and not a binder of the alias.
    pub fn target(&self) -> Option<&EntityLoc<ImplLoc>> {
        self.target.as_ref()
    }

    /// The dictionary the entry names, over the alias's parameters.
    pub fn dictionary(&self) -> &Evidence {
        &self.dictionary
    }

    /// The evidence of the target dictionary at a use of the alias ([ADR-0037]).
    ///
    /// `params` are the alias's parameters and `args` what the use fixed them to; the
    /// `assumptions` are the dictionaries the alias's own context holds, which the entry's
    /// nested dictionaries name.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    pub fn evidence(&self, params: &[Ty], args: &[Ty], assumptions: &[Evidence]) -> Evidence {
        self.dictionary
            .substitute(params, args)
            .inline_assumptions(assumptions)
    }

    /// The target with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            target: self.target.clone(),
            dictionary: self.dictionary.map_types(f),
        }
    }
}

/// One associated-type equation an impl provides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssocEquation {
    /// The associated type the equation is about.
    assoc: EntityLoc<AssocLoc>,
    /// The equation's own binders, as parameters of the impl member.
    parameters: Vec<Ty>,
    /// The kinds of the own binders, in the order they are declared.
    parameter_kinds: Vec<Kind>,
    /// The type the projection reduces to.
    ty: Ty,
}

impl AssocEquation {
    /// An equation of an impl.
    pub fn new(
        assoc: EntityLoc<AssocLoc>,
        parameters: Vec<Ty>,
        parameter_kinds: Vec<Kind>,
        ty: Ty,
    ) -> Self {
        Self {
            assoc,
            parameters,
            parameter_kinds,
            ty,
        }
    }

    /// The associated type the equation is about.
    pub fn assoc(&self) -> &EntityLoc<AssocLoc> {
        &self.assoc
    }

    /// The equation's own binders, as parameters of the impl member.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The kinds of the own binders, in the order they are declared.
    pub fn parameter_kinds(&self) -> &[Kind] {
        &self.parameter_kinds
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
            assoc: self.assoc.clone(),
            parameters: self.parameters.iter().map(&mut *f).collect(),
            parameter_kinds: self.parameter_kinds.clone(),
            ty: f(&self.ty),
        }
    }
}

/// The resolved shape of one impl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplType {
    /// The impl the shape belongs to.
    implementation: EntityLoc<ImplLoc>,
    /// The parameters of the impl, as parameters of its own type variables.
    parameters: Vec<Ty>,
    /// The kinds of the parameters, in the order they are declared.
    parameter_kinds: Vec<Kind>,
    /// Whether search never offers the impl, and only an entry names it.
    explicit: bool,
    /// The constraints the impl binds for its head, in the order they are written.
    constraints: Vec<ClassApplication>,
    /// The head, when it is a class application the surface can match.
    head: Option<ClassApplication>,
    /// The associated-type equations, in the order they are declared.
    equations: Vec<AssocEquation>,
    /// Whether the impl is visible outside its module.
    public: bool,
    /// The dictionary an alias declares, where the impl is an alias ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    alias: Option<AliasTarget>,
}

impl ImplType {
    /// The resolved shape of an impl.
    #[expect(
        clippy::too_many_arguments,
        reason = "the shape is one value with one field per fact of the declaration"
    )]
    pub fn new(
        implementation: EntityLoc<ImplLoc>,
        parameters: Vec<Ty>,
        parameter_kinds: Vec<Kind>,
        explicit: bool,
        constraints: Vec<ClassApplication>,
        head: Option<ClassApplication>,
        equations: Vec<AssocEquation>,
        public: bool,
    ) -> Self {
        Self {
            implementation,
            parameters,
            parameter_kinds,
            explicit,
            constraints,
            head,
            equations,
            public,
            alias: None,
        }
    }

    /// The impl the shape belongs to.
    pub fn implementation(&self) -> &EntityLoc<ImplLoc> {
        &self.implementation
    }

    /// The parameters of the impl, as parameters of its own type variables.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The kinds of the parameters, in the order they are declared.
    pub fn parameter_kinds(&self) -> &[Kind] {
        &self.parameter_kinds
    }

    /// Whether search never offers the impl, and only an entry names it.
    pub fn is_explicit(&self) -> bool {
        self.explicit
    }

    /// The constraints the impl binds for its head.
    pub fn constraints(&self) -> &[ClassApplication] {
        &self.constraints
    }

    /// The head, when it is a class application the surface can match.
    pub fn head(&self) -> Option<&ClassApplication> {
        self.head.as_ref()
    }

    /// The associated-type equations, in the order they are declared.
    pub fn equations(&self) -> &[AssocEquation] {
        &self.equations
    }

    /// The equation for `assoc`, if the impl provides one.
    pub fn equation(&self, assoc: &EntityLoc<AssocLoc>) -> Option<&AssocEquation> {
        self.equations
            .iter()
            .find(|equation| equation.assoc() == assoc)
    }

    /// The type the equation for `assoc` gives at `goal` ([ADR-0036]).
    ///
    /// `goal` is the class application the impl was chosen for, and the impl's parameters are
    /// read as what the head bound them to. An equation with own binders is not instantiated
    /// here: a caller that ascribes such an equation is compared by the pass that reads it.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn equation_at(&self, assoc: &EntityLoc<AssocLoc>, goal: &[Ty]) -> Option<Ty> {
        let head = self.head()?;
        let equation = self.equation(assoc)?;

        if !equation.parameters().is_empty() {
            return None;
        }

        let bindings =
            crate::canonical::match_impl_arguments(head.args(), goal, &self.implementation)?;
        let parameters = self.parameters();
        let args: Vec<Ty> = parameters
            .iter()
            .map(|parameter| {
                bindings
                    .iter()
                    .find(|(var, _)| &Ty::Param(var.clone()) == parameter)
                    .map_or_else(|| parameter.clone(), |(_, bound)| bound.clone())
            })
            .collect();

        Some(equation.ty().substitute(parameters, &args))
    }

    /// Whether the impl is visible outside its module.
    pub fn is_public(&self) -> bool {
        self.public
    }

    /// The dictionary the impl declares, where the impl is an alias ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn alias(&self) -> Option<&AliasTarget> {
        self.alias.as_ref()
    }

    /// The shape with the alias the impl declares ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn with_alias(mut self, alias: AliasTarget) -> Self {
        self.alias = Some(alias);
        self
    }

    /// The shape with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            implementation: self.implementation.clone(),
            parameters: self.parameters.iter().map(&mut *f).collect(),
            parameter_kinds: self.parameter_kinds.clone(),
            explicit: self.explicit,
            constraints: self
                .constraints
                .iter()
                .map(|constraint| constraint.map_args(&mut *f))
                .collect(),
            head: self.head.as_ref().map(|head| head.map_args(&mut *f)),
            equations: self
                .equations
                .iter()
                .map(|equation| equation.map_types(&mut *f))
                .collect(),
            public: self.public,
            alias: self.alias.as_ref().map(|alias| alias.map_types(&mut *f)),
        }
    }
}
