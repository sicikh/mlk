//! The canonical form of every type of a project ([ADR-0038]).
//!
//! A module's surface holds projections as they are written: they are neutral, because reducing
//! one may read an impl table of another module, and a surface that read one could cycle
//! ([ADR-0038]). This pass reduces them once for the whole project, over the surfaces of every
//! module the driver holds, and gives every consumer one value to compare types against.
//!
//! The pass is pure, total, and deterministic: the surfaces are read in the order of their
//! modules, an impl is matched forward-only through the class arguments of its head, and a
//! projection that would reduce through itself stays neutral.
//!
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md

use std::{collections::BTreeMap, sync::Arc};

use mlkc_hir_def::{AssocLoc, ClassLoc, EntityLoc, ImplLoc, ModuleId, TypeVarId, TypeVarOwner};

use crate::{AssocEquation, ClassType, ConstraintEquation, ImplType, ModuleTypes, Ty};

/// The canonical form of every type of a project, and the surfaces it was computed from.
///
/// The neutral surfaces are kept beside the forms: reducing a projection is a search of their
/// impl tables, and a type written in a body after the pass is reduced against the same tables
/// ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalTypes {
    /// The surfaces the forms were computed from, neutral.
    surfaces: BTreeMap<ModuleId, Arc<ModuleTypes>>,
    /// The surface of every module, with its types in normal form.
    modules: BTreeMap<ModuleId, Arc<ModuleTypes>>,
}

impl CanonicalTypes {
    /// The surface of `module` with its types in normal form, if the value holds one.
    pub fn types(&self, module: ModuleId) -> Option<&Arc<ModuleTypes>> {
        self.modules.get(&module)
    }

    /// The canonical surfaces, in the order of their modules.
    pub fn modules(&self) -> impl ExactSizeIterator<Item = (&ModuleId, &Arc<ModuleTypes>)> {
        self.modules.iter()
    }

    /// The neutral surface of `module`, if the value holds one.
    pub fn surface(&self, module: ModuleId) -> Option<&Arc<ModuleTypes>> {
        self.surfaces.get(&module)
    }

    /// The normal form of a type the surfaces do not hold, such as one a body writes.
    ///
    /// The search reads the same impl tables the pass read, so a type written in a body and a
    /// type stored in a surface agree on the form of a projection ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn normalize(&self, ty: &Ty) -> Ty {
        self.normalize_with(ty, &[])
    }

    /// The normal form of a type under the associated-type equations a body's constraint block
    /// ascribes ([ADR-0036]).
    ///
    /// A given is what the projection means inside the body: it reduces before the impl tables
    /// are read, and the equation of the impl only serves a projection the body did not ascribe.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn normalize_with(&self, ty: &Ty, givens: &[ConstraintEquation]) -> Ty {
        Reducer {
            surfaces: &self.surfaces,
            givens,
        }
        .normalize(ty, &mut Vec::new())
    }
}

/// Computes the canonical form of every type in `surfaces` ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
pub fn canonical_types(surfaces: BTreeMap<ModuleId, Arc<ModuleTypes>>) -> CanonicalTypes {
    let mut modules = BTreeMap::new();

    for (module, surface) in &surfaces {
        let reducer = Reducer {
            surfaces: &surfaces,
            givens: &[],
        };
        let mapped = surface.map_types(&mut |ty| reducer.normalize(ty, &mut Vec::new()));

        modules.insert(*module, Arc::new(mapped));
    }

    CanonicalTypes { surfaces, modules }
}

/// The projection being reduced, which is what a cycle is detected on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Projection {
    /// The class the projection is of.
    class: EntityLoc<ClassLoc>,
    /// The associated type.
    assoc: EntityLoc<AssocLoc>,
    /// The class arguments the impl is matched against.
    subject: Vec<Ty>,
    /// The associated type's own arguments.
    own: Vec<Ty>,
}

/// A reducer over the neutral surfaces of a project.
struct Reducer<'a, 'g> {
    /// The surfaces, by module, in the order the impl tables are read in.
    surfaces: &'a BTreeMap<ModuleId, Arc<ModuleTypes>>,
    /// The equations a constraint block ascribes, which reduce before the impl tables do.
    givens: &'g [ConstraintEquation],
}

impl Reducer<'_, '_> {
    /// The normal form of `ty`, with the projections it is under.
    ///
    /// A projection whose impl is not found, whose own arguments do not fill the equation, or
    /// whose reduction would read itself stays as it is, with its arguments in normal form: the
    /// value is deterministic even where the equations are not coherent ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn normalize(&self, ty: &Ty, stack: &mut Vec<Projection>) -> Ty {
        match ty {
            Ty::Error | Ty::Param(_) | Ty::Arrow | Ty::Bound(_) => ty.clone(),
            Ty::Adt { adt, args } => {
                Ty::Adt {
                    adt: adt.clone(),
                    args: args.iter().map(|arg| self.normalize(arg, stack)).collect(),
                }
            },
            Ty::Project { class, assoc, args } => self.reduce(class, assoc, args, stack),
            Ty::Fn { params, ret } => {
                Ty::function(
                    params
                        .iter()
                        .map(|param| self.normalize(param, stack))
                        .collect(),
                    self.normalize(ret, stack),
                )
            },
            Ty::App { fun, args } => {
                Ty::app(
                    self.normalize(fun, stack),
                    args.iter().map(|arg| self.normalize(arg, stack)).collect(),
                )
            },
            Ty::Dict { class, args } => {
                Ty::Dict {
                    class: class.clone(),
                    args: args.iter().map(|arg| self.normalize(arg, stack)).collect(),
                }
            },
            Ty::Lam { kind, body, .. } => Ty::lam(kind.clone(), self.normalize(body, stack)),
        }
    }

    /// The normal form of a projection: the equation of the impl its head matches, applied to
    /// the projection's arguments ([ADR-0036], [ADR-0038]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn reduce(
        &self,
        class: &EntityLoc<ClassLoc>,
        assoc: &EntityLoc<AssocLoc>,
        args: &[Ty],
        stack: &mut Vec<Projection>,
    ) -> Ty {
        let args: Vec<Ty> = args.iter().map(|arg| self.normalize(arg, stack)).collect();
        let neutral = || {
            Ty::Project {
                class: class.clone(),
                assoc: assoc.clone(),
                args: args.clone(),
            }
        };
        let Some(arity) = self.class(class).map(|shape| shape.parameters().len()) else {
            return neutral();
        };

        if args.len() < arity {
            return neutral();
        }

        let (subject, own) = args.split_at(arity);
        let projection = Projection {
            class: class.clone(),
            assoc: assoc.clone(),
            subject: subject.to_vec(),
            own: own.to_vec(),
        };

        if stack.contains(&projection) {
            return neutral();
        }

        stack.push(projection);

        let reduced = self
            .alias(class, assoc, subject, own)
            .or_else(|| self.given(class, assoc, &args))
            .or_else(|| self.equation(class, assoc, subject, own, stack))
            .map(|reduced| self.normalize(&reduced, stack));

        stack.pop();

        reduced.unwrap_or_else(neutral)
    }

    /// The type a class alias reduces to: its body at the class's arguments and its own
    /// ([ADR-0036]).
    ///
    /// A class alias is transparent: it carries no dictionary field, and an impl never provides
    /// it, so the body is the meaning of the projection wherever it is written.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn alias(
        &self,
        class: &EntityLoc<ClassLoc>,
        assoc: &EntityLoc<AssocLoc>,
        subject: &[Ty],
        own: &[Ty],
    ) -> Option<Ty> {
        let shape = self.class(class)?;
        let alias = shape.assoc(assoc)?;
        let body = alias.body()?;
        let parameters: Vec<Ty> = shape
            .parameters()
            .iter()
            .chain(alias.parameters())
            .cloned()
            .collect();
        let args: Vec<Ty> = subject.iter().chain(own).cloned().collect();

        Some(body.substitute(&parameters, &args))
    }

    /// The type an ascribed projection reduces to, if a given of the body ascribes it.
    ///
    /// A given is as rigid as the binder it belongs to: it applies when the projection is the
    /// one the equation is written about, with the same class and own arguments. It is not
    /// matched against a use the way an impl head is ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn given(
        &self,
        class: &EntityLoc<ClassLoc>,
        assoc: &EntityLoc<AssocLoc>,
        args: &[Ty],
    ) -> Option<Ty> {
        self.givens.iter().find_map(|given| {
            if given.assoc() != assoc || given.subject().class() != class {
                return None;
            }

            let split = given.subject().args().len();

            if args.len() != split + given.own().len()
                || &args[..split] != given.subject().args()
                || &args[split..] != given.own()
            {
                return None;
            }

            Some(given.ty().substitute(given.parameters(), given.own()))
        })
    }

    /// The equation a projection reduces through, applied to the subject and the own arguments.
    fn equation(
        &self,
        class: &EntityLoc<ClassLoc>,
        assoc: &EntityLoc<AssocLoc>,
        subject: &[Ty],
        own: &[Ty],
        stack: &mut Vec<Projection>,
    ) -> Option<Ty> {
        for module in self.surfaces.values() {
            for (implementation, shape) in module.impls() {
                if !shape.is_public() || shape.is_explicit() {
                    continue;
                }

                let Some(head) = shape.head() else {
                    continue;
                };

                if head.class() != class {
                    continue;
                }

                let Some(equation) = shape.equation(assoc) else {
                    continue;
                };

                if equation.parameters().len() != own.len() {
                    continue;
                }

                let pattern: Vec<Ty> = head
                    .args()
                    .iter()
                    .map(|arg| self.normalize(arg, stack))
                    .collect();
                let Some(bindings) = match_impl_arguments(&pattern, subject, implementation) else {
                    continue;
                };

                return Some(apply_equation(shape, equation, &bindings, own));
            }
        }

        None
    }

    /// The shape of a class, from the surface of the module that declares it.
    fn class(&self, class: &EntityLoc<ClassLoc>) -> Option<&ClassType> {
        self.surfaces
            .get(&class.module)
            .and_then(|surface| surface.class(class))
    }
}

/// The equation of `shape`, with the impl's parameters replaced by what they bound and the
/// associated type's own parameters by `own`.
fn apply_equation(
    shape: &ImplType,
    equation: &AssocEquation,
    bindings: &[(TypeVarId, Ty)],
    own: &[Ty],
) -> Ty {
    let parameters = shape.parameters();

    let args: Vec<Ty> = parameters
        .iter()
        .map(|parameter| {
            bindings
                .iter()
                .find(|(var, _)| &Ty::Param(var.clone()) == parameter)
                .map_or_else(|| parameter.clone(), |(_, bound)| bound.clone())
        })
        .collect();

    let ty = equation.ty().substitute(parameters, &args);

    ty.substitute(equation.parameters(), own)
}

/// One-way matching of an impl head against a goal: the bindings of the impl's parameters
/// ([ADR-0037]).
///
/// A parameter of the impl binds the subterm at its first occurrence, and every later occurrence
/// is checked against what it bound. A binder is rigid, and a parameter never binds one.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
pub fn match_impl_arguments(
    pattern: &[Ty],
    goal: &[Ty],
    implementation: &EntityLoc<ImplLoc>,
) -> Option<Vec<(TypeVarId, Ty)>> {
    let owner = EntityLoc::from(implementation.clone());
    let owns = |var: &TypeVarId| matches!(&var.owner, TypeVarOwner::Entity(declared) if declared == &owner);

    match_arguments(pattern, goal, &owns)
}

/// One-way matching of a list of patterns against a goal, where `owns` says which parameters
/// are the pattern's own ([ADR-0037]).
///
/// A parameter of the pattern binds the subterm at its first occurrence, and every later
/// occurrence is checked against what it bound. A parameter the pattern does not own is rigid.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
pub fn match_arguments(
    pattern: &[Ty],
    goal: &[Ty],
    owns: &dyn Fn(&TypeVarId) -> bool,
) -> Option<Vec<(TypeVarId, Ty)>> {
    if pattern.len() != goal.len() {
        return None;
    }

    let mut bindings = Vec::new();

    for (pattern, goal) in pattern.iter().zip(goal) {
        if !match_type(pattern, goal, owns, &mut bindings) {
            return None;
        }
    }

    Some(bindings)
}

/// One-way, first-order matching of one type against another ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
fn match_type(
    pattern: &Ty,
    goal: &Ty,
    owns: &dyn Fn(&TypeVarId) -> bool,
    bindings: &mut Vec<(TypeVarId, Ty)>,
) -> bool {
    match pattern {
        Ty::Param(var) if owns(var) => {
            match bindings.iter().find(|(bound, _)| bound == var) {
                Some((_, bound)) => bound == goal,
                None => {
                    bindings.push((var.clone(), goal.clone()));

                    true
                },
            }
        },
        Ty::Error => true,
        Ty::Param(_) | Ty::Arrow | Ty::Bound(_) => pattern == goal,
        Ty::Adt {
            adt,
            args: pattern_args,
        } => {
            let Ty::Adt {
                adt: goal_adt,
                args: goal_args,
            } = goal
            else {
                return false;
            };

            adt == goal_adt
                && pattern_args.len() == goal_args.len()
                && pattern_args
                    .iter()
                    .zip(goal_args)
                    .all(|(pattern, goal)| match_type(pattern, goal, owns, bindings))
        },
        Ty::Project {
            class,
            assoc,
            args: pattern_args,
        } => {
            let Ty::Project {
                class: goal_class,
                assoc: goal_assoc,
                args: goal_args,
            } = goal
            else {
                return false;
            };

            class == goal_class
                && assoc == goal_assoc
                && pattern_args.len() == goal_args.len()
                && pattern_args
                    .iter()
                    .zip(goal_args)
                    .all(|(pattern, goal)| match_type(pattern, goal, owns, bindings))
        },
        Ty::Dict {
            class,
            args: pattern_args,
        } => {
            let Ty::Dict {
                class: goal_class,
                args: goal_args,
            } = goal
            else {
                return false;
            };

            class == goal_class
                && pattern_args.len() == goal_args.len()
                && pattern_args
                    .iter()
                    .zip(goal_args)
                    .all(|(pattern, goal)| match_type(pattern, goal, owns, bindings))
        },
        Ty::App {
            fun,
            args: pattern_args,
        } => {
            let Ty::App {
                fun: goal_fun,
                args: goal_args,
            } = goal
            else {
                return false;
            };

            match_type(fun, goal_fun, owns, bindings)
                && pattern_args.len() == goal_args.len()
                && pattern_args
                    .iter()
                    .zip(goal_args)
                    .all(|(pattern, goal)| match_type(pattern, goal, owns, bindings))
        },
        Ty::Fn {
            params: pattern_params,
            ret: pattern_ret,
        } => {
            let Ty::Fn {
                params: goal_params,
                ret: goal_ret,
            } = goal
            else {
                return false;
            };

            pattern_params.len() == goal_params.len()
                && pattern_params
                    .iter()
                    .zip(goal_params)
                    .all(|(pattern, goal)| match_type(pattern, goal, owns, bindings))
                && match_type(pattern_ret, goal_ret, owns, bindings)
        },
        Ty::Lam { binder, kind, body } => {
            let Ty::Lam {
                binder: goal_binder,
                kind: goal_kind,
                body: goal_body,
            } = goal
            else {
                return false;
            };

            binder == goal_binder
                && kind == goal_kind
                && match_type(body, goal_body, owns, bindings)
        },
    }
}
