//! Discharging a goal: matching a class application against the impls in scope.
//!
//! The search is a pure function of the goal and of the surfaces the check was handed
//! ([ADR-0037]). The modules it reads are the closed set the goal alone computes: the module of
//! the class and the modules of the constructors in the arguments
//! ([ADR-0037], [ADR-0038]).
//!
//! [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md

use std::collections::BTreeSet;

use mlkc_hir_def::{
    AdtRef, ClassLoc, EntityLoc, ImplLoc, LocalDefId, LocalImplId, ModuleId, TypeVarId,
    TypeVarOwner,
};
use mlkc_hir_ty::{CheckDeps, ClassApplication, Evidence, Ty};

/// What discharging a goal produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GoalResult {
    /// One impl matches, and its context is discharged.
    Solved(Evidence),
    /// No impl discharges the goal: the explicit impls whose heads match, and the impls whose
    /// context dropped them.
    Unsatisfied {
        explicit: Vec<EntityLoc<ImplLoc>>,
        dropped: Vec<DroppedCandidate>,
    },
    /// More than one impl matches, and no layer decides between them.
    Ambiguous {
        /// The module impls that match, in the order the search read them.
        implementations: Vec<EntityLoc<ImplLoc>>,
        /// The local impls that match, by the names they are declared under.
        locals: Vec<mlkc_hir_def::Name>,
        /// How many constraint binders of the enclosing declaration match, when the goal is
        /// supplied by the assumptions and more than one of them takes it ([ADR-0037]).
        ///
        /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        binders: usize,
    },
    /// The goal cannot be decided here: it would read itself, and the check defers it.
    Deferred,
}

/// An impl whose head matches a goal but whose context the search could not discharge
/// ([ADR-0037]).
///
/// A candidate dropped by its context does not make its layer fall through to an outer one:
/// the nearer layer matched the head and owns the goal, and the failure names the context goal
/// that dropped the candidate.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DroppedCandidate {
    /// The impl the candidate would have built.
    pub implementation: EntityLoc<ImplLoc>,
    /// The context goal that dropped it.
    pub goal: ClassApplication,
}

/// What one search layer found for a goal ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Default)]
struct Layer {
    /// How many impls of the layer matched the goal's head.
    matched: usize,
    /// The candidates whose contexts hold, or are still flexible, and the evidence each builds.
    usable: Vec<(EntityLoc<ImplLoc>, Evidence)>,
    /// The candidates whose context had no impl.
    dropped: Vec<DroppedCandidate>,
}

/// The search for the impls that discharge the goals of one body.
pub(crate) struct Solver<'a> {
    /// What the check reads of the rest of the project.
    deps: &'a CheckDeps,
    /// The module the body belongs to, whose private impls are in scope.
    module: ModuleId,
    /// The constraints of the enclosing function or impl, which discharge a goal by name.
    assumptions: &'a [ClassApplication],
    /// The impls declared in the `local` blocks the body is inside, the innermost last.
    locals: &'a [LocalImplApplication],
    /// Whether only the closed set of public searched impls is consulted ([ADR-0037] §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    closed: bool,
}

/// An impl declared in a `local` block, as the search reads it ([ADR-0037]).
///
/// A local impl is one flat layer, and its dictionary is built where it is declared: the use
/// matches the head and passes the value, and what the impl's context needed was discharged
/// at the declaration.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalImplApplication {
    /// The impl itself.
    pub implementation: mlkc_hir_def::LocalImplId,
    /// The name the impl is declared under, which a diagnostic reads.
    pub name: mlkc_hir_def::Name,
    /// The class application of the head, over the impl's own parameters.
    pub head: ClassApplication,
    /// The impl's parameters, as the variables the head is written over.
    pub parameters: Vec<Ty>,
    /// The context the impl binds, over its own parameters.
    pub constraints: Vec<ClassApplication>,
    /// The equations the impl writes for the associated types of its class.
    pub equations: Vec<mlkc_hir_ty::AssocEquation>,
}

impl<'a> Solver<'a> {
    /// A solver over the surfaces of a check, with the assumptions of its body.
    pub(crate) fn new(
        deps: &'a CheckDeps,
        module: ModuleId,
        assumptions: &'a [ClassApplication],
    ) -> Self {
        Self {
            deps,
            module,
            assumptions,
            locals: &[],
            closed: false,
        }
    }

    /// The solver that consults only the closed set of public searched impls.
    ///
    /// This is the search that guides a split: assumptions, local impls, and the private impls
    /// of the module are nearer than the closed set, and they do not decide one ([ADR-0037]
    /// §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    pub(crate) fn closed_only(mut self) -> Self {
        self.closed = true;

        self
    }

    /// The solver with the local impls of the scopes the use is inside ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub(crate) fn with_locals(mut self, locals: &'a [LocalImplApplication]) -> Self {
        self.locals = locals;

        self
    }

    /// Whether an impl discharges `goal` (`[ADR-0037]`).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    pub(crate) fn solve(&self, goal: &ClassApplication) -> GoalResult {
        let mut visiting = Vec::new();

        self.solve_goal(goal, &mut visiting)
    }

    /// Whether two argument lists are the same type in normal form ([ADR-0037] §7.1).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn same_arguments(&self, left: &[Ty], right: &[Ty]) -> bool {
        let Some(canonical) = self.deps.canonical() else {
            return left == right;
        };

        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(left, right)| canonical.normalize(left) == canonical.normalize(right))
    }

    /// The search, with the goals it is under so that a cycle is deferred and not a loop.
    fn solve_goal(
        &self,
        goal: &ClassApplication,
        visiting: &mut Vec<ClassApplication>,
    ) -> GoalResult {
        // A goal that holds a mistake is the mistake's, and it is already reported.
        if goal.args().iter().any(Ty::is_error) {
            return GoalResult::Solved(Evidence::Error);
        }

        // A constraint of the enclosing function is a dictionary the caller supplies; it is
        // nearer than any impl, and it is chosen by name. A binder offers the goal it names and
        // the superclass projections of it, and the names are tried before the projections
        // ([ADR-0037]). A split is not guided by either.
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        if !self.closed {
            let named: Vec<usize> = self
                .assumptions
                .iter()
                .enumerate()
                .filter(|(_, given)| *given == goal)
                .map(|(index, _)| index)
                .collect();

            match named.as_slice() {
                [] => {},
                [index] => return GoalResult::Solved(Evidence::Assumption(*index)),
                several => {
                    return GoalResult::Ambiguous {
                        implementations: Vec::new(),
                        locals: Vec::new(),
                        binders: several.len(),
                    };
                },
            }

            let mut projections: Vec<(usize, u32, ClassApplication)> = Vec::new();

            for (index, given) in self.assumptions.iter().enumerate() {
                let Some(class) = self
                    .deps
                    .types(given.class().module)
                    .and_then(|types| types.class(given.class()))
                else {
                    continue;
                };

                for (field, superclass) in class.superclasses().iter().enumerate() {
                    if superclass.class() != goal.class() {
                        continue;
                    }

                    let args: Vec<Ty> = superclass
                        .args()
                        .iter()
                        .map(|arg| arg.substitute(class.parameters(), given.args()))
                        .collect();

                    if self.same_arguments(&args, goal.args()) {
                        projections.push((
                            index,
                            field as u32,
                            ClassApplication::new(goal.class().clone(), args),
                        ));
                    }
                }
            }

            match projections.as_slice() {
                [] => {},
                [(index, field, projected)] => {
                    let given = &self.assumptions[*index];

                    return GoalResult::Solved(Evidence::Project {
                        evidence: Box::new(Evidence::Assumption(*index)),
                        base: given.class().clone(),
                        class: goal.class().clone(),
                        args: projected.args().to_vec(),
                        index: *field,
                    });
                },
                several => {
                    return GoalResult::Ambiguous {
                        implementations: Vec::new(),
                        locals: Vec::new(),
                        binders: several.len(),
                    };
                },
            }
        }

        // The impls declared in the `local` blocks the use is inside are one flat layer, nearer
        // than the module's impls and nearer than the closed set ([ADR-0037]). A local impl's
        // dictionary is built where it is declared, so a use that matches its head passes that
        // value and has nothing left to discharge.
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let locals: Vec<&LocalImplApplication> = if self.closed {
            Vec::new()
        } else {
            self.locals
                .iter()
                .filter(|local| {
                    local.head.class() == goal.class()
                        && match_arguments(
                            local.head.args(),
                            goal.args(),
                            PatternOwner::Local(local.implementation),
                        )
                        .is_some()
                })
                .collect()
        };

        match locals.as_slice() {
            [] => {},
            [local] => return GoalResult::Solved(Evidence::LocalImpl(local.implementation)),
            several => {
                return GoalResult::Ambiguous {
                    implementations: Vec::new(),
                    locals: several.iter().map(|local| local.name.clone()).collect(),
                    binders: 0,
                };
            },
        }

        if visiting.iter().any(|seen| seen == goal) {
            return GoalResult::Deferred;
        }

        visiting.push(goal.clone());

        // The layers of [ADR-0037]: the private impls of this module shadow the public ones,
        // and the public ones are the closed set. An explicit impl is in neither. A layer that
        // matched the head owns the goal, even when every candidate of it was dropped by its
        // context: the search does not fall through to an outer layer.
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let mut layer = {
            let private = if self.closed {
                Layer::default()
            } else {
                self.candidates(goal, visiting, true)
            };

            if private.matched > 0 {
                private
            } else {
                self.candidates(goal, visiting, false)
            }
        };

        visiting.pop();

        if layer.usable.is_empty() {
            return GoalResult::Unsatisfied {
                explicit: self.explicit_matches(goal),
                dropped: layer.dropped,
            };
        }

        match layer.usable.len() {
            1 => {
                let (_, evidence) = layer.usable.pop().unwrap_or_else(|| {
                    unreachable!("a candidate of one is a candidate");
                });

                GoalResult::Solved(evidence)
            },
            _ => {
                GoalResult::Ambiguous {
                    implementations: layer
                        .usable
                        .into_iter()
                        .map(|(implementation, _)| implementation)
                        .collect(),
                    locals: Vec::new(),
                    binders: 0,
                }
            },
        }
    }

    /// The usable candidates of one search layer ([ADR-0037]).
    ///
    /// `private` chooses the private impls of this module, which a use in the module shadows
    /// the public ones with; the public layer is the closed set of the goal.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn candidates(
        &self,
        goal: &ClassApplication,
        visiting: &mut Vec<ClassApplication>,
        private: bool,
    ) -> Layer {
        let mut layer = Layer::default();

        for module in self.closed_set(goal.class(), goal.args()) {
            if private && module != self.module {
                continue;
            }

            let Some(types) = self.deps.types(module) else {
                continue;
            };

            for (entity, shape) in types.impls() {
                if shape.is_explicit() || shape.is_public() == private {
                    continue;
                }

                let Some(head) = shape.head() else {
                    continue;
                };

                if head.class() != goal.class() {
                    continue;
                }

                let Some(bindings) = match_arguments(
                    head.args(),
                    goal.args(),
                    PatternOwner::Implementation(entity),
                ) else {
                    continue;
                };

                layer.matched += 1;

                let mut dropped = None;
                let mut evidence = Vec::new();

                for context in shape.constraints() {
                    let context = substitute_application(context, &bindings);

                    match self.solve_goal(&context, visiting) {
                        GoalResult::Solved(found) => evidence.push(found),
                        GoalResult::Deferred => evidence.push(Evidence::Error),
                        GoalResult::Unsatisfied { .. } => {
                            dropped = Some(context);
                            break;
                        },
                        GoalResult::Ambiguous { .. } => {
                            // An ambiguous context keeps the candidate, so the ambiguity stays
                            // loud instead of letting another candidate win silently ([ADR-0037]).
                            //
                            // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                            evidence.push(Evidence::Error);
                        },
                    }
                }

                if let Some(goal) = dropped {
                    layer.dropped.push(DroppedCandidate {
                        implementation: entity.clone(),
                        goal,
                    });

                    continue;
                }

                let mut usable = true;

                // An alias declares the dictionary of its target at the alias's parameters:
                // what the dictionary is is fixed where the alias is declared, and the use only
                // reads the parameters off the goal ([ADR-0036]).
                //
                // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                if let Some(alias) = shape.alias() {
                    let parameters = shape.parameters();
                    let args = parameters
                        .iter()
                        .map(|parameter| {
                            match parameter {
                                Ty::Param(var) => {
                                    bindings
                                        .iter()
                                        .find(|(bound, _)| bound == var)
                                        .map(|(_, ty)| ty.clone())
                                },
                                _ => None,
                            }
                        })
                        .collect::<Option<Vec<_>>>();
                    let Some(args) = args else {
                        continue;
                    };

                    layer
                        .usable
                        .push((entity.clone(), alias.evidence(parameters, &args, &evidence)));

                    continue;
                }

                // The superclass dictionaries are chosen where the impl is declared, against
                // the impl's own context, and they are the first fields of the dictionary
                // ([ADR-0040]). The search reads the impl's module, not the module of the use
                // ([ADR-0037]).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
                let mut superclasses = Vec::new();
                let class_shape = self
                    .deps
                    .types(goal.class().module)
                    .and_then(|types| types.class(goal.class()));
                let assumptions: Vec<ClassApplication> = shape
                    .constraints()
                    .iter()
                    .map(|context| substitute_application(context, &bindings))
                    .collect();

                if let Some(class_shape) = class_shape {
                    let solver = Solver {
                        deps: self.deps,
                        module: entity.module,
                        assumptions: &assumptions,
                        locals: &[],
                        closed: self.closed,
                    };

                    for superclass in class_shape.superclasses() {
                        // The superclass names the class's parameters: the goal fixes them.
                        let args: Vec<Ty> = superclass
                            .args()
                            .iter()
                            .map(|arg| arg.substitute(class_shape.parameters(), goal.args()))
                            .collect();
                        let goal = ClassApplication::new(superclass.class().clone(), args);

                        match solver.solve_goal(&goal, visiting) {
                            GoalResult::Solved(found) => superclasses.push(found),
                            GoalResult::Deferred | GoalResult::Ambiguous { .. } => {
                                superclasses.push(Evidence::Error);
                            },
                            GoalResult::Unsatisfied { .. } => {
                                dropped = Some(goal);
                                usable = false;
                                break;
                            },
                        }
                    }
                }

                if !usable {
                    if let Some(goal) = dropped {
                        layer.dropped.push(DroppedCandidate {
                            implementation: entity.clone(),
                            goal,
                        });
                    }

                    continue;
                }

                layer.usable.push((entity.clone(), Evidence::Impl {
                    implementation: entity.clone(),
                    goal: goal.clone(),
                    context: evidence,
                    superclasses,
                }));
            }
        }

        layer
    }

    /// The explicit impls of the closed set whose heads match the goal ([ADR-0037]).
    ///
    /// Search never offers one, and a failed goal names them, with the entry that would pass
    /// them, so a person is told what to write instead ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn explicit_matches(&self, goal: &ClassApplication) -> Vec<EntityLoc<ImplLoc>> {
        let mut matches = Vec::new();

        for module in self.closed_set(goal.class(), goal.args()) {
            let Some(types) = self.deps.types(module) else {
                continue;
            };

            for (entity, shape) in types.impls() {
                if !shape.is_explicit() || (!shape.is_public() && module != self.module) {
                    continue;
                }

                let Some(head) = shape.head() else {
                    continue;
                };

                if head.class() != goal.class()
                    || match_arguments(
                        head.args(),
                        goal.args(),
                        PatternOwner::Implementation(entity),
                    )
                    .is_none()
                {
                    continue;
                }

                matches.push(entity.clone());
            }
        }

        matches
    }

    /// The modules the goal may find an impl in: the class's and the constructor's ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn closed_set(&self, class: &EntityLoc<ClassLoc>, args: &[Ty]) -> BTreeSet<ModuleId> {
        let mut modules = BTreeSet::new();

        modules.insert(class.module);
        modules.insert(self.module);

        for arg in args {
            constructors_of(arg, &mut modules);
        }

        modules
    }
}

/// The modules of the type constructors a type holds, at any depth.
fn constructors_of(ty: &Ty, modules: &mut BTreeSet<ModuleId>) {
    match ty {
        Ty::Adt { adt, args } => {
            // A data type a body declares is not a constructor of any module: the impls that
            // serve it are local impls of the same body ([ADR-0036]).
            //
            // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
            if let AdtRef::Module(adt) = adt {
                modules.insert(adt.module);
            }

            for arg in args {
                constructors_of(arg, modules);
            }
        },
        Ty::Project { class, args, .. } => {
            modules.insert(class.module);

            for arg in args {
                constructors_of(arg, modules);
            }
        },
        Ty::Dict { class, args } => {
            modules.insert(class.module);

            for arg in args {
                constructors_of(arg, modules);
            }
        },
        Ty::App { fun, args } => {
            constructors_of(fun, modules);

            for arg in args {
                constructors_of(arg, modules);
            }
        },
        Ty::Fn { params, ret } => {
            for param in params {
                constructors_of(param, modules);
            }

            constructors_of(ret, modules);
        },
        Ty::Lam { body, .. } => constructors_of(body, modules),
        Ty::Error | Ty::Param(_) | Ty::Arrow | Ty::Bound(_) => {},
    }
}

/// One-way matching of a head against a goal: the bindings of the impl's parameters.
pub(crate) fn match_arguments(
    pattern: &[Ty],
    goal: &[Ty],
    owner: PatternOwner,
) -> Option<Vec<(TypeVarId, Ty)>> {
    if pattern.len() != goal.len() {
        return None;
    }

    let mut bindings = Vec::new();

    for (pattern, goal) in pattern.iter().zip(goal) {
        if !match_type(pattern, goal, owner, &mut bindings) {
            return None;
        }
    }

    Some(bindings)
}

/// What owns the parameters a head matches ([ADR-0037]).
///
/// A module impl's parameters are owned by its entity; an impl declared inside a body owns its
/// own ([ADR-0038]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, Copy)]
pub(crate) enum PatternOwner<'a> {
    /// A module impl, by its entity.
    Implementation(&'a EntityLoc<ImplLoc>),
    /// An impl declared inside a body.
    Local(LocalImplId),
}

impl PatternOwner<'_> {
    /// Whether `var` is a parameter of the owner.
    fn owns(&self, var: &TypeVarId) -> bool {
        match self {
            Self::Implementation(implementation) => {
                matches!(
                    &var.owner,
                    TypeVarOwner::Entity(owner)
                        if owner == &EntityLoc::from((**implementation).clone())
                )
            },
            Self::Local(implementation) => {
                matches!(
                    &var.owner,
                    TypeVarOwner::Local(LocalDefId::Impl(owner)) if owner == implementation
                )
            },
        }
    }
}

/// One-way, first-order matching of one type against another ([ADR-0037]).
///
/// A parameter of the impl binds the subterm at its first occurrence, and every later
/// occurrence is checked against what it bound. A binder is rigid, and a parameter never binds
/// one ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
fn match_type(
    pattern: &Ty,
    goal: &Ty,
    owner: PatternOwner<'_>,
    bindings: &mut Vec<(TypeVarId, Ty)>,
) -> bool {
    match pattern {
        Ty::Param(var) if owner.owns(var) => {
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
                    .all(|(pattern, goal)| match_type(pattern, goal, owner, bindings))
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
                    .all(|(pattern, goal)| match_type(pattern, goal, owner, bindings))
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
                    .all(|(pattern, goal)| match_type(pattern, goal, owner, bindings))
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

            match_type(fun, goal_fun, owner, bindings)
                && pattern_args.len() == goal_args.len()
                && pattern_args
                    .iter()
                    .zip(goal_args)
                    .all(|(pattern, goal)| match_type(pattern, goal, owner, bindings))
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
                    .all(|(pattern, goal)| match_type(pattern, goal, owner, bindings))
                && match_type(pattern_ret, goal_ret, owner, bindings)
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
                && match_type(body, goal_body, owner, bindings)
        },
    }
}

/// A class application with the impl's parameters replaced by what they bound.
pub(crate) fn substitute_application(
    application: &ClassApplication,
    bindings: &[(TypeVarId, Ty)],
) -> ClassApplication {
    ClassApplication::new(
        application.class().clone(),
        application
            .args()
            .iter()
            .map(|arg| substitute_type(arg, bindings))
            .collect(),
    )
}

/// A type with the impl's parameters replaced by what they bound.
fn substitute_type(ty: &Ty, bindings: &[(TypeVarId, Ty)]) -> Ty {
    match ty {
        Ty::Param(var) => {
            bindings
                .iter()
                .find(|(bound, _)| bound == var)
                .map_or_else(|| ty.clone(), |(_, bound)| bound.clone())
        },
        Ty::Adt { adt, args } => {
            Ty::Adt {
                adt: adt.clone(),
                args: args
                    .iter()
                    .map(|arg| substitute_type(arg, bindings))
                    .collect(),
            }
        },
        Ty::Project { class, assoc, args } => {
            Ty::Project {
                class: class.clone(),
                assoc: assoc.clone(),
                args: args
                    .iter()
                    .map(|arg| substitute_type(arg, bindings))
                    .collect(),
            }
        },
        Ty::Dict { class, args } => {
            Ty::Dict {
                class: class.clone(),
                args: args
                    .iter()
                    .map(|arg| substitute_type(arg, bindings))
                    .collect(),
            }
        },
        Ty::App { fun, args } => {
            Ty::app(
                substitute_type(fun, bindings),
                args.iter()
                    .map(|arg| substitute_type(arg, bindings))
                    .collect(),
            )
        },
        Ty::Fn { params, ret } => {
            Ty::Fn {
                params: params
                    .iter()
                    .map(|param| substitute_type(param, bindings))
                    .collect(),
                ret: Box::new(substitute_type(ret, bindings)),
            }
        },
        Ty::Lam { binder, kind, body } => {
            Ty::lam(kind.clone(), {
                let _ = binder;

                substitute_type(body, bindings)
            })
        },
        Ty::Error | Ty::Arrow | Ty::Bound(_) => ty.clone(),
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, AdtLoc, Attributes, ClassData, EntityData, EntityLoc, ImplData, ItemLocLike,
        ItemSyntaxLoc, ItemTreeBuilder, ModuleId, Name, PathRoot, PlainPath, PlainPathId,
        Visibility,
    };
    use mlkc_hir_ty::{Builtins, CheckDeps, ClassApplication, ImplType, ModuleTypes, Ty};
    use mlkc_vfs::FileId;

    use super::{GoalResult, Solver};

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    fn builder(name: &str) -> ItemTreeBuilder {
        ItemTreeBuilder::new(
            module(),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new(name)])),
        )
    }

    fn adt(tree: &mlkc_hir_def::ItemTree, name: &str) -> EntityLoc<AdtLoc> {
        let (item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new(name)))
            .expect("the data type");

        EntityLoc {
            module: tree.module(),
            item: AdtLoc::try_from(item).expect("a data type"),
        }
    }

    fn basics() -> (EntityLoc<AdtLoc>, EntityLoc<AdtLoc>) {
        let mut builder = builder("main");
        builder.declare(
            Some(Name::new("Int")),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("Bool")),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();

        (adt(&tree, "Int"), adt(&tree, "Bool"))
    }

    #[test]
    fn a_goal_with_no_impl_is_unsatisfied() {
        let (int, _) = basics();
        let mut builder = builder("main");
        builder.declare(
            Some(Name::new("Eq")),
            EntityData::Class(ClassData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ClassData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );

        let tree = builder.finish();
        let (item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new("Eq")))
            .expect("the class");
        let class = EntityLoc {
            module: tree.module(),
            item: mlkc_hir_def::ClassLoc::try_from(item).expect("a class"),
        };
        let builtins = Builtins::new(int.clone(), int.clone(), int.clone(), int.clone());
        let deps = CheckDeps::new(builtins);
        let solver = Solver::new(&deps, module(), &[]);

        assert_eq!(
            solver.solve(&ClassApplication::new(class, vec![Ty::adt(int)])),
            GoalResult::Unsatisfied {
                explicit: Vec::new(),
                dropped: Vec::new(),
            },
        );
    }

    #[test]
    fn an_impl_takes_its_place_in_the_surface() {
        let (int, _) = basics();
        let mut builder = builder("main");
        builder.declare(
            Some(Name::new("Eq")),
            EntityData::Class(ClassData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ClassData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("eq-int")),
            EntityData::Impl(ImplData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ImplData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();
        let (class_item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new("Eq")))
            .expect("the class");
        let class = EntityLoc {
            module: tree.module(),
            item: mlkc_hir_def::ClassLoc::try_from(class_item).expect("a class"),
        };
        let (impl_item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new("eq-int")))
            .expect("the impl");
        let implementation = EntityLoc {
            module: tree.module(),
            item: mlkc_hir_def::ImplLoc::try_from(impl_item).expect("an impl"),
        };

        let mut types = ModuleTypes::new();
        types.insert_impl(
            implementation.clone(),
            ImplType::new(
                implementation,
                Vec::new(),
                Vec::new(),
                false,
                Vec::new(),
                Some(ClassApplication::new(class.clone(), vec![Ty::adt(
                    int.clone(),
                )])),
                Vec::new(),
                true,
            ),
        );

        let builtins = Builtins::new(int.clone(), int.clone(), int.clone(), int.clone());
        let deps = CheckDeps::new(builtins).with_types(module(), std::sync::Arc::new(types));
        let solver = Solver::new(&deps, module(), &[]);

        assert!(matches!(
            solver.solve(&ClassApplication::new(class, vec![Ty::adt(int)])),
            GoalResult::Solved(_),
        ));
    }

    #[test]
    fn a_layer_that_matched_does_not_fall_through_to_an_outer_one() {
        let (int, _) = basics();
        let mut builder = builder("main");
        builder.declare(
            Some(Name::new("Eq")),
            EntityData::Class(ClassData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ClassData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("Ord")),
            EntityData::Class(ClassData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ClassData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );
        builder.declare(
            Some(Name::new("eq-private")),
            EntityData::Impl(ImplData {
                attributes: Attributes::default(),
                ..ImplData::default()
            }),
            ItemSyntaxLoc::root().child(2),
        );
        builder.declare(
            Some(Name::new("eq-public")),
            EntityData::Impl(ImplData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ImplData::default()
            }),
            ItemSyntaxLoc::root().child(3),
        );

        let tree = builder.finish();
        let class = |name: &str| {
            let (item, _) = tree
                .entities()
                .find(|(item, _)| item.name() == Some(&Name::new(name)))
                .expect("the class");

            EntityLoc {
                module: tree.module(),
                item: mlkc_hir_def::ClassLoc::try_from(item).expect("a class"),
            }
        };
        let eq = class("Eq");
        let ord = class("Ord");
        let implementation = |name: &str| {
            let (item, _) = tree
                .entities()
                .find(|(item, _)| item.name() == Some(&Name::new(name)))
                .expect("the impl");

            EntityLoc {
                module: tree.module(),
                item: mlkc_hir_def::ImplLoc::try_from(item).expect("an impl"),
            }
        };
        let private = implementation("eq-private");
        let public = implementation("eq-public");
        let int_ty = Ty::adt(int.clone());

        let mut types = ModuleTypes::new();
        types.insert_impl(
            private.clone(),
            ImplType::new(
                private,
                Vec::new(),
                Vec::new(),
                false,
                vec![ClassApplication::new(ord, vec![int_ty.clone()])],
                Some(ClassApplication::new(eq.clone(), vec![int_ty.clone()])),
                Vec::new(),
                false,
            ),
        );
        types.insert_impl(
            public.clone(),
            ImplType::new(
                public,
                Vec::new(),
                Vec::new(),
                false,
                Vec::new(),
                Some(ClassApplication::new(eq.clone(), vec![int_ty.clone()])),
                Vec::new(),
                true,
            ),
        );

        let builtins = Builtins::new(int.clone(), int.clone(), int.clone(), int.clone());
        let deps = CheckDeps::new(builtins).with_types(module(), std::sync::Arc::new(types));
        let solver = Solver::new(&deps, module(), &[]);
        let result = solver.solve(&ClassApplication::new(eq, vec![int_ty]));

        let GoalResult::Unsatisfied { dropped, .. } = result else {
            panic!("the private layer matched and must own the goal: {result:?}");
        };

        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].goal.class(), &class("Ord"));
    }

    #[test]
    fn a_failed_goal_names_the_explicit_impls_that_match() {
        let (int, _) = basics();
        let mut builder = builder("main");
        builder.declare(
            Some(Name::new("Eq")),
            EntityData::Class(ClassData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..ClassData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("eq-any")),
            EntityData::Impl(ImplData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                explicit: true,
                ..ImplData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();
        let (class_item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new("Eq")))
            .expect("the class");
        let class = EntityLoc {
            module: tree.module(),
            item: mlkc_hir_def::ClassLoc::try_from(class_item).expect("a class"),
        };
        let (impl_item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new("eq-any")))
            .expect("the impl");
        let implementation = EntityLoc {
            module: tree.module(),
            item: mlkc_hir_def::ImplLoc::try_from(impl_item).expect("an impl"),
        };

        let mut types = ModuleTypes::new();
        types.insert_impl(
            implementation.clone(),
            ImplType::new(
                implementation.clone(),
                Vec::new(),
                Vec::new(),
                true,
                Vec::new(),
                Some(ClassApplication::new(class.clone(), vec![Ty::adt(
                    int.clone(),
                )])),
                Vec::new(),
                true,
            ),
        );

        let builtins = Builtins::new(int.clone(), int.clone(), int.clone(), int.clone());
        let deps = CheckDeps::new(builtins).with_types(module(), std::sync::Arc::new(types));
        let solver = Solver::new(&deps, module(), &[]);

        assert_eq!(
            solver.solve(&ClassApplication::new(class, vec![Ty::adt(int)])),
            GoalResult::Unsatisfied {
                explicit: vec![implementation],
                dropped: Vec::new(),
            },
        );
    }
}
