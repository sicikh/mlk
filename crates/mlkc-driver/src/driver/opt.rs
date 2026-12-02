//! The optimizations the driver runs: the MIR passes of one body, and the Thin-LTO phase of one
//! module ([ADR-0042]).
//!
//! The pass is a pure function of the values it is keyed by ([ADR-0009]): the MIR passes read
//! the SSA form of a body and the purity the Thin-LTO phase proved, and the Thin-LTO phase
//! reads every SSA body of a module and the functions the module exports. The driver decides
//! which passes run, and a value equal to the one it holds is the value it holds
//! ([ADR-0008]).
//!
//! [adr-0008]: ../../docs/adr/0008-compiler-driver.md
//! [adr-0009]: ../../docs/adr/0009-pass-contract.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use mlkc_codegen_wasm::ModuleMir;
use mlkc_hir_def::BodyEntityLoc;
use mlkc_mir::{Bodies, Body, FunctionLoc};
use mlkc_mir_opt::InlineBudget;

use super::{Driver, MirOptSlot, Optimization, Optimizations, Pass, ThinLtoSlot, Unit};

/// The optimized bodies of one module, and what the Thin-LTO phase proved about them.
///
/// The bodies are the SSA forms of the HIR bodies the module declares, with the inlined calls
/// and the unreachable functions emptied; `pure` and `reachable` are the two call-graph
/// attributes the phase computes ([ADR-0005], [ADR-0042]).
///
/// [adr-0005]: ../../docs/adr/0005-compiler-pipeline.md
/// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThinLto {
    /// The optimized bodies, by the HIR body that declares them.
    pub(crate) bodies: BTreeMap<BodyEntityLoc, Arc<Bodies>>,
    /// The functions of the module that cannot be observed.
    pub(crate) pure: BTreeSet<FunctionLoc>,
    /// The functions of the module a program can call.
    pub(crate) reachable: BTreeSet<FunctionLoc>,
}

impl Driver {
    /// The optimized MIR of `owner`: the Thin-LTO value of its module with the enabled MIR
    /// passes applied ([ADR-0042]).
    ///
    /// `None` when the body has no SSA form, or when the Thin-LTO phase of its module had none.
    ///
    /// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
    pub fn mir_opt(&mut self, owner: &BodyEntityLoc) -> Option<Arc<Bodies>> {
        let lto = self.thin_lto(owner.module())?;
        let options = self.options;
        let passes = options.mir_passes();
        let set = options.mir_optimizations();
        let body = lto.bodies.get(owner)?;
        let unit = Unit::Body(owner.clone());

        let held = self
            .mir_opts
            .get(owner)
            .filter(|slot| Arc::ptr_eq(&slot.lto, &lto) && slot.passes == set)
            .map(|slot| Arc::clone(&slot.value));

        if let Some(value) = held {
            self.stats.consulted(Pass::MirOpt, &unit, true, true);

            return Some(value);
        }

        self.stats.consulted(
            Pass::MirOpt,
            &unit,
            self.mir_opts.contains_key(owner),
            false,
        );

        let started = self.ticking();
        let pure = &lto.pure;
        let value = self.guarded(
            |driver| format!("optimizing {}", driver.body_context(owner)),
            || {
                if passes.is_empty() {
                    Arc::clone(body)
                } else {
                    Arc::new(mlkc_mir_opt::run(body, &passes, pure))
                }
            },
        );

        self.stats.ran(Pass::MirOpt, &unit, self.clock, started);

        let value = value?;

        // A body equal to the one the driver holds is the value it holds ([ADR-0008]).
        //
        // [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
        let value = match self.mir_opts.get(owner) {
            Some(slot) if *slot.value == *value => {
                self.stats.kept(Pass::MirOpt, &unit);

                Arc::clone(&slot.value)
            },
            _ => value,
        };

        self.mir_opts.insert(owner.clone(), MirOptSlot {
            lto,
            passes: set,
            value: Arc::clone(&value),
        });

        Some(value)
    }

    /// The Thin-LTO value of `module`: purity, inlining, and reachability over its bodies
    /// ([ADR-0042]).
    ///
    /// `None` when a body of the module has no SSA form, or when the module is not one the
    /// front end read clean.
    ///
    /// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
    pub(crate) fn thin_lto(&mut self, module: mlkc_hir_def::ModuleId) -> Option<Arc<ThinLto>> {
        let mir = self.mir_module(module)?;

        let lowered = self.lower(module.0)?;
        let options = self.options;
        let set = options.thin_lto_optimizations();
        let budget = options.inline_budget();
        let owners: Vec<BodyEntityLoc> = lowered
            .bodies()
            .iter()
            .map(|body| body.owner().clone())
            .collect();
        let inputs = self.check_inputs(module)?;
        let mut ssas = Vec::with_capacity(owners.len());

        for owner in &owners {
            ssas.push(self.mir_ssa_with(owner, &inputs)?);
        }

        let unit = Unit::Module(module);
        let held = self
            .thin_ltos
            .get(&module)
            .filter(|slot| {
                Arc::ptr_eq(&slot.lowered, &lowered)
                    && Arc::ptr_eq(&slot.module, &mir)
                    && slot.passes == set
                    && slot.budget == budget
                    && slot.ssas.len() == ssas.len()
                    && slot
                        .ssas
                        .iter()
                        .zip(&ssas)
                        .all(|(held, current)| Arc::ptr_eq(held, current))
            })
            .map(|slot| Arc::clone(&slot.value));

        if let Some(value) = held {
            self.stats.consulted(Pass::ThinLto, &unit, true, true);

            return Some(value);
        }

        self.stats.consulted(
            Pass::ThinLto,
            &unit,
            self.thin_ltos.contains_key(&module),
            false,
        );

        let started = self.ticking();
        let value = self.guarded(
            |driver| {
                format!(
                    "optimizing the module `{}`",
                    driver.unit_name(&Unit::Module(module)),
                )
            },
            || optimized(&mir, &owners, &ssas, set, budget),
        );

        self.stats.ran(Pass::ThinLto, &unit, self.clock, started);

        let value = Arc::new(value?);

        let value = match self.thin_ltos.get(&module) {
            Some(slot) if *slot.value == *value => {
                self.stats.kept(Pass::ThinLto, &unit);

                Arc::clone(&slot.value)
            },
            _ => value,
        };

        self.thin_ltos.insert(module, ThinLtoSlot {
            lowered,
            module: mir,
            ssas,
            passes: set,
            budget,
            value: Arc::clone(&value),
        });

        Some(value)
    }
}

/// The Thin-LTO value of a module over the SSA forms of its bodies.
fn optimized(
    mir: &ModuleMir,
    owners: &[BodyEntityLoc],
    ssas: &[Arc<Bodies>],
    passes: Optimizations,
    budget: InlineBudget,
) -> ThinLto {
    let mut bodies: BTreeMap<BodyEntityLoc, Arc<Bodies>> = owners
        .iter()
        .zip(ssas)
        .map(|(owner, bodies)| (owner.clone(), Arc::clone(bodies)))
        .collect();
    let mut functions: Vec<Arc<Body>> = bodies
        .values()
        .flat_map(|bodies| bodies.iter().cloned())
        .collect();

    // Which functions cannot be observed: an analysis the later passes read, not a rewrite of
    // the bodies.
    let pure = if passes.contains(Optimization::Purity) {
        mlkc_mir_opt::purity(&functions)
    } else {
        BTreeSet::new()
    };

    // The inlining runs before reachability, so that a callee whose last call site was inlined
    // is a function nothing reaches.
    if passes.contains(Optimization::Inline) {
        let replacements = mlkc_mir_opt::inline(&functions, budget);

        if !replacements.is_empty() {
            for bodies in bodies.values_mut() {
                if !bodies
                    .iter()
                    .any(|body| replacements.contains_key(&body.function))
                {
                    continue;
                }

                let next: Vec<Arc<Body>> = bodies
                    .iter()
                    .map(|body| {
                        replacements
                            .get(&body.function)
                            .cloned()
                            .unwrap_or_else(|| Arc::clone(body))
                    })
                    .collect();

                *bodies = Arc::new(Bodies { bodies: next });
            }

            functions = bodies
                .values()
                .flat_map(|bodies| bodies.iter().cloned())
                .collect();
        }
    }

    let reachable = if passes.contains(Optimization::Reachability) {
        let roots: BTreeSet<FunctionLoc> = mir
            .functions
            .iter()
            .filter(|function| function.exported)
            .map(|function| function.function.clone())
            .collect();
        let reachable = mlkc_mir_opt::reachable(&functions, &roots);

        for bodies in bodies.values_mut() {
            if bodies.iter().all(|body| reachable.contains(&body.function)) {
                continue;
            }

            let next: Vec<Arc<Body>> = bodies
                .iter()
                .map(|body| {
                    if reachable.contains(&body.function) {
                        Arc::clone(body)
                    } else {
                        Arc::new(mlkc_mir_opt::emptied(body))
                    }
                })
                .collect();

            *bodies = Arc::new(Bodies { bodies: next });
        }

        reachable
    } else {
        BTreeSet::new()
    };

    ThinLto {
        bodies,
        pure,
        reachable,
    }
}
