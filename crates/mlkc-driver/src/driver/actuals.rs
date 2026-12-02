//! The actual function of every expected declaration.
//!
//! `#[expect]` declares a name of a platform interface, and `#[actual]` implements it. Which
//! actual implements which expectation is a property of the project a host assembled --- the
//! modules it recorded --- and not of the source: a platform is another set of actual modules,
//! and a parse of a common module is the same on every platform.
//!
//! The pairs are found by name within a project. A function is paired with the one expected
//! declaration of its project that has the name, and the signatures of the two have to agree.
//! The value is what the construction of MIR reads: a call of an expected function is lowered
//! to the function that runs.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use mlkc_diagnostics::{Category, DiagKind, Diagnostic, Level};
use mlkc_hir_def::{
    BodyEntityLoc, BodyLoc, EntityData, EntityLoc, FunctionLoc, ItemLoc, ItemLocLike, ModuleId,
    Name, ProjectId,
};
use mlkc_hir_ty::{Actuals, ModuleTypes};
use mlkc_span::Span;

use super::{ActualsSlot, Driver, Lowered, Pass, Unit};

/// What pairing the declarations of a project reported.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ActualError {
    /// An expected declaration has no actual function.
    ExpectedWithoutActual {
        /// The expected declaration.
        expected: EntityLoc<FunctionLoc>,
    },
    /// An actual function implements no expected declaration.
    ActualWithoutExpected {
        /// The actual function.
        actual: EntityLoc<FunctionLoc>,
    },
    /// A project declares more than one expected function of one name.
    DuplicateExpected {
        /// The name both declarations are about.
        name: Name,
        /// The declaration written first.
        first: EntityLoc<FunctionLoc>,
    },
    /// A project declares more than one actual function of one name.
    DuplicateActual {
        /// The name both functions are about.
        name: Name,
        /// The function written first.
        first: EntityLoc<FunctionLoc>,
    },
    /// The signature of an actual function is not the one of its expected declaration.
    ActualSignature {
        /// The expected declaration.
        expected: EntityLoc<FunctionLoc>,
        /// The actual function.
        actual: EntityLoc<FunctionLoc>,
    },
    /// An expected or actual function is generic, and pairing one is not read yet.
    GenericActual {
        /// The function.
        function: EntityLoc<FunctionLoc>,
    },
}

impl ActualError {
    fn message(&self) -> String {
        match self {
            Self::ExpectedWithoutActual { expected } => {
                format!(
                    "the expected function `{expected:?}` has no actual function in the project",
                )
            },
            Self::ActualWithoutExpected { actual } => {
                format!(
                    "the actual function `{actual:?}` implements no expected function of the \
                     project",
                )
            },
            Self::DuplicateExpected { name, .. } => {
                format!(
                    "the project declares the expected function `{name:?}` more than once: an \
                     expected name is one name of a project",
                )
            },
            Self::DuplicateActual { name, .. } => {
                format!(
                    "the project implements the expected function `{name:?}` more than once: an \
                     expected name has one actual function",
                )
            },
            Self::ActualSignature { expected, actual } => {
                format!(
                    "the actual function `{actual:?}` does not have the signature of the expected \
                     function `{expected:?}`",
                )
            },
            Self::GenericActual { function } => {
                format!(
                    "`{function:?}` is declared `#[expect]` or `#[actual]` and declares type \
                     parameters, which pairing does not read yet",
                )
            },
        }
    }
}

impl DiagKind for ActualError {
    fn level(&self) -> Level {
        Level::Error
    }

    fn category(&self) -> Category {
        Category::Link
    }

    fn code(&self) -> &'static str {
        match self {
            Self::ExpectedWithoutActual { .. } => "04",
            Self::ActualWithoutExpected { .. } => "05",
            Self::DuplicateExpected { .. } => "06",
            Self::DuplicateActual { .. } => "07",
            Self::ActualSignature { .. } => "08",
            Self::GenericActual { .. } => "09",
        }
    }
}

/// One declaration the pairing read.
struct Declaration {
    /// The project whose expected names the function belongs to.
    project: ProjectId,
    /// The module that declares the function.
    module: ModuleId,
    /// The function.
    function: FunctionLoc,
    /// The name the pairing is by.
    name: Name,
    /// Whether the declaration is the name a platform provides.
    expected: bool,
    /// Whether the declaration implements an expected name.
    actual: bool,
    /// Whether the declaration declares type parameters or constraints.
    generic: bool,
}

impl Driver {
    /// The actual function of every expected declaration of the projects of the graph.
    ///
    /// `None` when a module the pairing reads is not one the front end read clean: a project
    /// whose modules are not whole has no pairing to hand to the construction of MIR.
    pub(super) fn actuals(&mut self) -> Option<Arc<Actuals>> {
        let mut modules: Vec<ModuleId> = Vec::new();

        for (project, _) in self.projects.projects() {
            modules.extend(self.projects.modules_of(project));
        }

        modules.sort_unstable();
        modules.dedup();

        let mut lowered: Vec<Arc<Lowered>> = Vec::with_capacity(modules.len());

        for module in &modules {
            lowered.push(self.lower(module.0)?);
        }

        if let Some(slot) = &self.actuals
            && slot.modules == modules
            && slot
                .lowered
                .iter()
                .zip(&lowered)
                .all(|(held, current)| Arc::ptr_eq(held, current))
        {
            let unit = self.actuals_unit();
            self.stats.consulted(Pass::Actuals, &unit, true, true);

            return Some(Arc::clone(&slot.value));
        }

        let unit = self.actuals_unit();
        let started = self.ticking();

        let mut declarations: Vec<Declaration> = Vec::new();

        for (module, lowered) in modules.iter().zip(&lowered) {
            let Some(project) = self.projects.project_of(*module).cloned() else {
                continue;
            };
            let tree = lowered.item_tree();

            for (item, _) in tree.entities() {
                let Some(EntityData::Function(data)) = tree.entity_data(item.clone()) else {
                    continue;
                };

                if !data.attributes.expect && !data.attributes.actual {
                    continue;
                }

                let Ok(function) = FunctionLoc::try_from(item.clone()) else {
                    continue;
                };

                declarations.push(Declaration {
                    project: project.clone(),
                    module: *module,
                    name: item.name().cloned().unwrap_or_else(Name::missing),
                    function,
                    expected: data.attributes.expect,
                    actual: data.attributes.actual,
                    generic: !data.type_parameters.is_empty()
                        || !data.constraints.binders.is_empty()
                        || !data.constraints.equations.is_empty(),
                });
            }
        }

        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        let mut expected: BTreeMap<(ProjectId, String), &Declaration> = BTreeMap::new();
        let mut actuals: Vec<&Declaration> = Vec::new();

        for declaration in &declarations {
            if declaration.expected {
                let key = (
                    declaration.project.clone(),
                    declaration.name.as_str().to_owned(),
                );

                if let Some(first) = expected.get(&key) {
                    diagnostics.push(self.actual_diagnostic(
                        ActualError::DuplicateExpected {
                            name: declaration.name.clone(),
                            first: entity_of(first),
                        },
                        declaration,
                    ));
                    continue;
                }

                expected.insert(key, declaration);
            }

            if declaration.actual {
                actuals.push(declaration);
            }
        }

        let mut pairs = BTreeMap::new();
        let mut seen_actuals: BTreeSet<(ProjectId, String)> = BTreeSet::new();

        for actual in actuals {
            let key = (actual.project.clone(), actual.name.as_str().to_owned());
            let diagnostic_place = self.actual_place(actual);

            if !seen_actuals.insert(key.clone()) {
                diagnostics.push(diagnostic_of(
                    ActualError::DuplicateActual {
                        name: actual.name.clone(),
                        first: entity_of(actual),
                    },
                    diagnostic_place,
                    None,
                ));
                continue;
            }

            let Some(expected) = expected.get(&key) else {
                diagnostics.push(diagnostic_of(
                    ActualError::ActualWithoutExpected {
                        actual: entity_of(actual),
                    },
                    diagnostic_place,
                    None,
                ));
                continue;
            };

            if actual.generic || expected.generic {
                diagnostics.push(diagnostic_of(
                    ActualError::GenericActual {
                        function: entity_of(actual),
                    },
                    diagnostic_place,
                    None,
                ));
                continue;
            }

            let expected_entity = entity_of(expected);
            let actual_entity = entity_of(actual);

            if !self.actual_signatures_agree(&expected_entity, &actual_entity) {
                diagnostics.push(diagnostic_of(
                    ActualError::ActualSignature {
                        expected: expected_entity.clone(),
                        actual: actual_entity,
                    },
                    diagnostic_place,
                    None,
                ));
                continue;
            }

            pairs.insert(body_of(&expected_entity), body_of(&actual_entity));
        }

        for ((_, name), expected) in &expected {
            if seen_actuals.contains(&(expected.project.clone(), name.clone())) {
                continue;
            }

            diagnostics.push(diagnostic_of(
                ActualError::ExpectedWithoutActual {
                    expected: entity_of(expected),
                },
                self.actual_place(expected),
                None,
            ));
        }

        let value = Arc::new(Actuals::new(pairs));

        self.stats.ran(Pass::Actuals, &unit, self.clock, started);

        self.actuals = Some(ActualsSlot {
            modules,
            lowered,
            value: Arc::clone(&value),
            diagnostics: Arc::from(diagnostics),
        });

        Some(value)
    }

    /// What pairing the declarations of the projects reported.
    ///
    /// A host reads it after the pairing pass has run, which is what builds the pairs the
    /// diagnostics are about; a driver that has not paired anything reports nothing.
    pub fn actuals_diagnostics(&self) -> Arc<[Diagnostic]> {
        self.actuals.as_ref().map_or_else(
            || Arc::from(Vec::new()),
            |slot| Arc::clone(&slot.diagnostics),
        )
    }

    /// The unit the counters of the pairing are counted under: the standard library when the
    /// graph holds it, and the first project of the graph otherwise.
    fn actuals_unit(&self) -> Unit {
        let project = self
            .projects
            .project(&ProjectId::new(mlkc_stdlib::PROJECT))
            .map(|_| ProjectId::new(mlkc_stdlib::PROJECT))
            .or_else(|| self.projects.projects().next().map(|(id, _)| id.clone()));

        project.map_or(Unit::Project(ProjectId::new("")), Unit::Project)
    }

    /// Where a declaration is written.
    fn actual_place(&mut self, declaration: &Declaration) -> Option<Span> {
        self.lower(declaration.module.0).and_then(|lowered| {
            lowered
                .item_range(&ItemLoc::Function(declaration.function.clone()))
                .map(|range| {
                    Span {
                        file: declaration.module.0,
                        range,
                    }
                })
        })
    }

    /// The diagnostic of a pairing mistake, at the place of `declaration`.
    fn actual_diagnostic(&mut self, error: ActualError, declaration: &Declaration) -> Diagnostic {
        diagnostic_of(error, self.actual_place(declaration), None)
    }

    /// Whether the two functions cross the ABI with one signature.
    fn actual_signatures_agree(
        &mut self,
        expected: &EntityLoc<FunctionLoc>,
        actual: &EntityLoc<FunctionLoc>,
    ) -> bool {
        let (Some(expected_types), Some(actual_types)) = (
            self.module_types(expected.module),
            self.module_types(actual.module),
        ) else {
            return false;
        };

        abi_signature(&expected_types, expected) == abi_signature(&actual_types, actual)
    }
}

/// The entity of a declaration.
fn entity_of(declaration: &Declaration) -> EntityLoc<FunctionLoc> {
    EntityLoc {
        module: declaration.module,
        item: declaration.function.clone(),
    }
}

/// The body entity of a function.
fn body_of(entity: &EntityLoc<FunctionLoc>) -> BodyEntityLoc {
    BodyEntityLoc {
        module: entity.module,
        item: BodyLoc::Function(entity.item.clone()),
    }
}

/// The ABI signature of a function, as its module's surface says it.
fn abi_signature(types: &ModuleTypes, entity: &EntityLoc<FunctionLoc>) -> Option<mlkc_hir_ty::Ty> {
    types.abi_signature_of(&BodyEntityLoc {
        module: entity.module,
        item: BodyLoc::Function(entity.item.clone()),
    })
}

/// A pairing diagnostic and the places it is about.
fn diagnostic_of(error: ActualError, primary: Option<Span>, secondary: Option<Span>) -> Diagnostic {
    let mut diagnostic = Diagnostic::from_kind(&error, error.message());

    if let Some(span) = primary {
        diagnostic = diagnostic.with_primary(span, "");
    }

    if let Some(span) = secondary {
        diagnostic = diagnostic.with_secondary(span, "");
    }

    diagnostic
}
