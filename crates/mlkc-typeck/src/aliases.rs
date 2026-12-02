//! The dictionary an alias impl declares ([ADR-0036], [ADR-0037]).
//!
//! An alias's right-hand side is an entry: a target impl, the type arguments it is applied to,
//! and the dictionaries its context binds. The entry is resolved where the alias is declared,
//! against the alias's own parameters and context, so every use of the alias gets one stable
//! dictionary rather than a second resolution ([ADR-0036]).
//!
//! The template is the [`Evidence`] the entry names over the alias's parameters: what search
//! or an entry gets at a use is that evidence with the parameters read as the use fixed them,
//! and with the alias's own context inlined where the nested dictionaries name it ([ADR-0037]).
//!
//! [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
//! [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md

use std::sync::Arc;

use mlkc_hir_def::{
    EntityData, EntityLoc, ImplLoc, ItemLoc, ItemTree, Kind, ModuleId, Name, Namespace, PathAnchor,
    PathData, TypeVarId,
    item_data::{DictionaryEntryData, EntryData, ImplBodyData},
};
use mlkc_hir_ty::{
    AliasTarget, CheckDeps, ClassApplication, Evidence, ImplType, ModuleTypes, Ty,
    match_impl_arguments,
};

use crate::{
    diagnostic::{TypeDiag, TypeError, TypePlace},
    goal::{GoalResult, Solver},
    resolve::PathResolver,
};

/// Resolves the entry of every alias impl of the module into the dictionary it declares.
///
/// The pass runs after every impl shape is in the surface, so an alias may name an impl declared
/// later in its module, and before the member ABI pass, which reads the shapes as they are.
pub(crate) fn resolve_aliases(
    tree: &ItemTree,
    resolver: &mut PathResolver<'_>,
    deps: &CheckDeps,
    types: &mut ModuleTypes,
    diagnostics: &mut Vec<TypeDiag>,
) {
    let aliases: Vec<(EntityLoc<ImplLoc>, EntryData)> = tree
        .entities()
        .filter_map(|(item, _)| {
            let Some(EntityData::Impl(data)) = tree.entity_data(item.clone()) else {
                return None;
            };
            let ImplBodyData::Entry(entry) = &data.body else {
                return None;
            };
            let implementation = ImplLoc::try_from(item).ok()?;

            Some((
                EntityLoc {
                    module: tree.module(),
                    item: implementation,
                },
                entry.clone(),
            ))
        })
        .collect();

    if aliases.is_empty() {
        return;
    }

    // An entry that leaves a context binder open is discharged by search, and the search reads
    // the impls of the alias's own module as well as those of its closure.
    let surfaces = deps
        .clone()
        .with_types(tree.module(), Arc::new(types.clone()));

    for (entity, entry) in aliases {
        let Some(shape) = types.implementation(&entity).cloned() else {
            continue;
        };
        let Some(head) = shape.head().cloned() else {
            continue;
        };

        let kinds: Vec<Kind> = shape.parameter_kinds().to_vec();
        let names = types
            .constraint_names(&EntityLoc::from(entity.clone()))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let assumptions: Vec<(Name, ClassApplication)> = names
            .into_iter()
            .zip(shape.constraints().iter().cloned())
            .collect();
        let place = TypePlace::Entity(ItemLoc::Impl(entity.item.clone()));
        let mut templates = EntryResolver {
            module: tree.module(),
            deps: &surfaces,
            types,
            kinds: &kinds,
            assumptions: &assumptions,
            visiting: Vec::new(),
            place,
        };

        if let Some(found) = templates.resolve(resolver, &entry, &head, diagnostics) {
            types.insert_impl(
                entity,
                shape.with_alias(AliasTarget::new(found.target, found.evidence)),
            );
        }
    }
}

/// What an entry resolved to: the impl it named, where it named one, and its dictionary.
struct Resolved {
    /// The impl the entry named, for the visibility rules the alias's declaration carries.
    target: Option<EntityLoc<ImplLoc>>,
    /// The dictionary the entry supplies.
    evidence: Evidence,
}

/// The resolution of the entries of one alias.
struct EntryResolver<'a> {
    /// The module the alias is declared in, whose layers an open binder reads.
    module: ModuleId,
    /// The surfaces of the project, with the module's own among them.
    deps: &'a CheckDeps,
    /// The surface of the module being resolved, for its own impl shapes.
    types: &'a ModuleTypes,
    /// The kinds of the alias's parameters, which an entry's type arguments mention.
    kinds: &'a [Kind],
    /// The binder names of the alias's context, and the goals they hold.
    assumptions: &'a [(Name, ClassApplication)],
    /// The impls whose entries are being resolved, for a cycle to be a mistake and not a loop.
    visiting: Vec<EntityLoc<ImplLoc>>,
    /// Where every diagnostic of the alias is written.
    place: TypePlace,
}

impl EntryResolver<'_> {
    /// The evidence an entry supplies for `goal` ([ADR-0037]).
    ///
    /// The entry is a binder of the alias's context, an impl, or an alias of one, and its
    /// nested braces supply the target's context. A binder the entry does not fill falls
    /// through to the alias's own assumptions and to search, in the alias's module.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn resolve(
        &mut self,
        resolver: &mut PathResolver<'_>,
        entry: &EntryData,
        goal: &ClassApplication,
        diagnostics: &mut Vec<TypeDiag>,
    ) -> Option<Resolved> {
        if let Some(index) = self
            .assumptions
            .iter()
            .position(|(name, _)| name == &entry.name)
        {
            if !entry.type_args.is_empty()
                || !entry.dictionaries.is_empty()
                || &self.assumptions[index].1 != goal
            {
                diagnostics.push(TypeDiag::new(
                    TypeError::DictionaryEntryMismatch {
                        name: entry.name.clone(),
                        goal: goal.clone(),
                    },
                    self.place.clone(),
                ));

                return None;
            }

            return Some(Resolved {
                target: None,
                evidence: Evidence::Assumption(index),
            });
        }

        let Some(implementation) = self.entity_of(resolver, &entry.name, diagnostics) else {
            diagnostics.push(TypeDiag::new(
                TypeError::UnknownDictionaryEntry {
                    name: entry.name.clone(),
                },
                self.place.clone(),
            ));

            return None;
        };
        let Some(shape) = self.shape_of(&implementation) else {
            diagnostics.push(TypeDiag::new(
                TypeError::UnknownDictionaryEntry {
                    name: entry.name.clone(),
                },
                self.place.clone(),
            ));

            return None;
        };

        if self.visiting.contains(&implementation) {
            diagnostics.push(TypeDiag::new(
                TypeError::DictionaryEntryCycle { goal: goal.clone() },
                self.place.clone(),
            ));

            return None;
        }

        let args = self.instantiate(resolver, &shape, entry, goal, diagnostics)?;
        let head = shape.head()?;
        let parameters = shape.parameters().to_vec();
        let bound = ClassApplication::new(
            head.class().clone(),
            head.args()
                .iter()
                .map(|arg| arg.substitute(&parameters, &args))
                .collect(),
        );

        if &bound != goal {
            diagnostics.push(TypeDiag::new(
                TypeError::DictionaryEntryMismatch {
                    name: entry.name.clone(),
                    goal: goal.clone(),
                },
                self.place.clone(),
            ));

            return None;
        }

        let goals: Vec<ClassApplication> = shape
            .constraints()
            .iter()
            .map(|constraint| {
                ClassApplication::new(
                    constraint.class().clone(),
                    constraint
                        .args()
                        .iter()
                        .map(|arg| arg.substitute(&parameters, &args))
                        .collect(),
                )
            })
            .collect();

        self.visiting.push(implementation.clone());

        let context = self.context(&shape, &goals, entry, resolver, diagnostics);

        self.visiting.pop();

        if let Some(alias) = shape.alias() {
            return Some(Resolved {
                target: Some(implementation.clone()),
                evidence: alias.evidence(&parameters, &args, &context),
            });
        }

        let superclasses = self.superclasses(&bound, &goals, diagnostics);

        Some(Resolved {
            target: Some(implementation.clone()),
            evidence: Evidence::Impl {
                implementation,
                goal: bound,
                context,
                superclasses,
            },
        })
    }

    /// The implementation `name` denotes, by the anchor the lowering left on it.
    fn entity_of(
        &self,
        resolver: &mut PathResolver<'_>,
        name: &Name,
        diagnostics: &mut Vec<TypeDiag>,
    ) -> Option<EntityLoc<ImplLoc>> {
        let anchor = resolver.anchor(name, Namespace::Impl);

        if matches!(anchor, PathAnchor::Unresolved) {
            return None;
        }

        let path = PathData::ident(name.clone(), anchor);
        let (entity, errors) = resolver.entity_of(&path, Namespace::Impl);

        for error in errors {
            diagnostics.push(TypeDiag::new(error, self.place.clone()));
        }

        let entity = entity?;

        Some(EntityLoc {
            module: entity.module,
            item: ImplLoc::try_from(entity.item).ok()?,
        })
    }

    /// The shape of an impl, from the surface of its module.
    fn shape_of(&self, implementation: &EntityLoc<ImplLoc>) -> Option<ImplType> {
        if implementation.module == self.module {
            return self.types.implementation(implementation).cloned();
        }

        self.deps
            .types(implementation.module)
            .and_then(|types| types.implementation(implementation))
            .cloned()
    }

    /// The arguments of the target, from the entry's `[]` list and the goal its head matches.
    fn instantiate(
        &self,
        resolver: &mut PathResolver<'_>,
        shape: &ImplType,
        entry: &EntryData,
        goal: &ClassApplication,
        diagnostics: &mut Vec<TypeDiag>,
    ) -> Option<Vec<Ty>> {
        let parameters: Vec<TypeVarId> = shape
            .parameters()
            .iter()
            .filter_map(|parameter| {
                match parameter {
                    Ty::Param(var) => Some(var.clone()),
                    _ => None,
                }
            })
            .collect();

        if parameters.len() != shape.parameters().len() || entry.type_args.len() > parameters.len()
        {
            diagnostics.push(TypeDiag::new(
                TypeError::DictionaryEntryMismatch {
                    name: entry.name.clone(),
                    goal: goal.clone(),
                },
                self.place.clone(),
            ));

            return None;
        }

        let head = shape.head()?;
        let mut args: Vec<Option<Ty>> = vec![None; parameters.len()];

        if head.class() != goal.class() {
            diagnostics.push(TypeDiag::new(
                TypeError::DictionaryEntryMismatch {
                    name: entry.name.clone(),
                    goal: goal.clone(),
                },
                self.place.clone(),
            ));

            return None;
        }

        let Some(bindings) = match_impl_arguments(head.args(), goal.args(), shape.implementation())
        else {
            diagnostics.push(TypeDiag::new(
                TypeError::DictionaryEntryMismatch {
                    name: entry.name.clone(),
                    goal: goal.clone(),
                },
                self.place.clone(),
            ));

            return None;
        };

        for (var, bound) in bindings {
            if let Some(index) = parameters.iter().position(|parameter| parameter == &var) {
                args[index] = Some(bound);
            }
        }

        for (index, written) in entry.type_args.iter().enumerate() {
            let (ty, errors) = resolver.type_of_in(written, self.kinds);

            for error in errors {
                diagnostics.push(TypeDiag::new(error, self.place.clone()));
            }

            match &args[index] {
                Some(bound) if bound != &ty => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::DictionaryEntryMismatch {
                            name: entry.name.clone(),
                            goal: goal.clone(),
                        },
                        self.place.clone(),
                    ));

                    return None;
                },
                _ => args[index] = Some(ty),
            }
        }

        if let Some(parameter) = args.iter().position(Option::is_none) {
            diagnostics.push(TypeDiag::new(
                TypeError::AliasTargetNotDetermined {
                    implementation: shape.implementation().item.clone(),
                    parameter,
                },
                self.place.clone(),
            ));

            return None;
        }

        Some(args.into_iter().flatten().collect())
    }

    /// The dictionaries of the target's context, in the order it declares them.
    fn context(
        &mut self,
        shape: &ImplType,
        goals: &[ClassApplication],
        entry: &EntryData,
        resolver: &mut PathResolver<'_>,
        diagnostics: &mut Vec<TypeDiag>,
    ) -> Vec<Evidence> {
        let names = self.constraint_names(shape.implementation());
        let mut slots: Vec<Option<Evidence>> = goals.iter().map(|_| None).collect();

        for dictionary in &entry.dictionaries {
            let DictionaryEntryData::Named { binder, entry } = dictionary else {
                continue;
            };
            let Some(index) = names.iter().position(|name| name == binder) else {
                diagnostics.push(TypeDiag::new(
                    TypeError::UnknownDictionaryEntry {
                        name: binder.clone(),
                    },
                    self.place.clone(),
                ));

                continue;
            };

            if slots[index].is_some() {
                diagnostics.push(TypeDiag::new(
                    TypeError::DuplicateDictionaryEntry {
                        binder: binder.clone(),
                    },
                    self.place.clone(),
                ));

                continue;
            }

            slots[index] = Some(self.entry_or_error(resolver, entry, &goals[index], diagnostics));
        }

        let mut next = 0;

        for dictionary in &entry.dictionaries {
            let DictionaryEntryData::Plain(entry) = dictionary else {
                continue;
            };

            while next < goals.len() && slots[next].is_some() {
                next += 1;
            }

            if next >= goals.len() {
                diagnostics.push(TypeDiag::new(
                    TypeError::AliasEntrySurplus {
                        implementation: shape.implementation().item.clone(),
                    },
                    self.place.clone(),
                ));

                break;
            }

            slots[next] = Some(self.entry_or_error(resolver, entry, &goals[next], diagnostics));
            next += 1;
        }

        goals
            .iter()
            .zip(slots)
            .map(|(goal, slot)| {
                match slot {
                    Some(evidence) => evidence,
                    None => self.search(goal, diagnostics),
                }
            })
            .collect()
    }

    /// The evidence an entry supplies, or the error evidence of one that does not.
    fn entry_or_error(
        &mut self,
        resolver: &mut PathResolver<'_>,
        entry: &EntryData,
        goal: &ClassApplication,
        diagnostics: &mut Vec<TypeDiag>,
    ) -> Evidence {
        self.resolve(resolver, entry, goal, diagnostics)
            .map_or(Evidence::Error, |found| found.evidence)
    }

    /// A dictionary an entry leaves open, from the alias's assumptions and search
    /// ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn search(&self, goal: &ClassApplication, diagnostics: &mut Vec<TypeDiag>) -> Evidence {
        let applications: Vec<ClassApplication> = self
            .assumptions
            .iter()
            .map(|(_, goal)| goal.clone())
            .collect();
        let solver = Solver::new(self.deps, self.module, &applications);

        match solver.solve(goal) {
            GoalResult::Solved(evidence) => evidence,
            GoalResult::Unsatisfied { explicit, dropped } => {
                diagnostics.push(TypeDiag::new(
                    TypeError::UnsatisfiedConstraint {
                        goal: goal.clone(),
                        explicit: explicit.into_iter().map(|entity| entity.item).collect(),
                        dropped: dropped
                            .into_iter()
                            .map(|candidate| (candidate.implementation.item, candidate.goal))
                            .collect(),
                    },
                    self.place.clone(),
                ));

                Evidence::Error
            },
            GoalResult::Ambiguous {
                implementations,
                locals,
                binders,
            } => {
                diagnostics.push(TypeDiag::new(
                    TypeError::AmbiguousConstraint {
                        goal: goal.clone(),
                        implementations: implementations
                            .into_iter()
                            .map(|entity| entity.item)
                            .collect(),
                        locals,
                        binders,
                    },
                    self.place.clone(),
                ));

                Evidence::Error
            },
            GoalResult::Deferred => {
                diagnostics.push(TypeDiag::new(
                    TypeError::DictionaryEntryCycle { goal: goal.clone() },
                    self.place.clone(),
                ));

                Evidence::Error
            },
        }
    }

    /// The binder names of an impl's context, from the surface of its module.
    fn constraint_names(&self, implementation: &EntityLoc<ImplLoc>) -> Vec<Name> {
        let types = if implementation.module == self.module {
            Some(self.types)
        } else {
            self.deps
                .types(implementation.module)
                .map(std::convert::AsRef::as_ref)
        };

        types
            .and_then(|types| types.constraint_names(&EntityLoc::from(implementation.clone())))
            .map(<[_]>::to_vec)
            .unwrap_or_default()
    }

    /// The superclass dictionaries of an impl application, chosen in the impl's module
    /// ([ADR-0037]).
    ///
    /// The dictionaries of the impl's context are the assumptions the choice is made against:
    /// a superclass over a context binder takes that dictionary, and its `Assumption` names the
    /// context field the lowering reads.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn superclasses(
        &self,
        application: &ClassApplication,
        context: &[ClassApplication],
        diagnostics: &mut Vec<TypeDiag>,
    ) -> Vec<Evidence> {
        let Some(class) = self
            .deps
            .types(application.class().module)
            .and_then(|types| types.class(application.class()))
            .cloned()
        else {
            return Vec::new();
        };
        let solver = Solver::new(self.deps, class.class().module, context);
        let mut superclasses = Vec::with_capacity(class.superclasses().len());

        for superclass in class.superclasses() {
            let args: Vec<Ty> = superclass
                .args()
                .iter()
                .map(|arg| arg.substitute(class.parameters(), application.args()))
                .collect();
            let goal = ClassApplication::new(superclass.class().clone(), args);

            match solver.solve(&goal) {
                GoalResult::Solved(evidence) => superclasses.push(evidence),
                GoalResult::Unsatisfied { explicit, dropped } => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::UnsatisfiedConstraint {
                            goal,
                            explicit: explicit.into_iter().map(|entity| entity.item).collect(),
                            dropped: dropped
                                .into_iter()
                                .map(|candidate| (candidate.implementation.item, candidate.goal))
                                .collect(),
                        },
                        self.place.clone(),
                    ));

                    superclasses.push(Evidence::Error);
                },
                GoalResult::Ambiguous {
                    implementations,
                    locals,
                    binders,
                } => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::AmbiguousConstraint {
                            goal,
                            implementations: implementations
                                .into_iter()
                                .map(|entity| entity.item)
                                .collect(),
                            locals,
                            binders,
                        },
                        self.place.clone(),
                    ));

                    superclasses.push(Evidence::Error);
                },
                GoalResult::Deferred => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::DictionaryEntryCycle { goal },
                        self.place.clone(),
                    ));

                    superclasses.push(Evidence::Error);
                },
            }
        }

        superclasses
    }
}
