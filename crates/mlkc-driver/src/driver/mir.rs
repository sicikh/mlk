//! The MIR of a body: the CFG form the checked body is lowered into, and its SSA form.

use std::sync::Arc;

use mlkc_diagnostics::DiagKind;
use mlkc_hir_def::BodyEntityLoc;
use mlkc_hir_ty::CheckDeps;
use mlkc_mir::Bodies;
use mlkc_mir_build::{construct_ssa, lower_body as lower_mir};

use super::{CheckInputs, Driver, MirSlot, Pass, SsaSlot, Unit, entries_are_the_same};

impl Driver {
    /// The MIR of `owner` in the CFG form: the checked body lowered, before SSA ([ADR-0019]).
    ///
    /// The value holds every function the HIR body declares, flat: the body of the entity first,
    /// and the functions lifted out of it --- the functions declared in a `local`, and the
    /// lambdas (§[`mlkc_mir::Bodies`]).
    ///
    /// `None` when the body is not one the front end read clean: the file has no parse, the
    /// parser reported a mistake about it, the lowering of the HIR reported a mistake about the
    /// body, or the check of it did. A body whose meaning is a mistake has no MIR, so no back end
    /// meets an expression whose meaning is one.
    ///
    /// [ADR-0019]: ../../docs/adr/0019-mir.md
    pub fn mir(&mut self, owner: &BodyEntityLoc) -> Option<Arc<Bodies>> {
        self.checked_mir(owner)
    }

    /// The MIR of `owner` in the SSA form: the CFG form with block parameters ([ADR-0019]).
    ///
    /// The pass reads the CFG form and nothing else, so a second pull is the value the first one
    /// returned.
    ///
    /// [ADR-0019]: ../../docs/adr/0019-mir.md
    pub fn mir_ssa(&mut self, owner: &BodyEntityLoc) -> Option<Arc<Bodies>> {
        let inputs = self.check_inputs(owner.module())?;

        self.mir_ssa_with(owner, &inputs)
    }

    /// The SSA form of a body, against the inputs of its check already gathered ([`CheckInputs`]).
    ///
    /// A loop that lowers every body of a module gathers the inputs once and hands them to
    /// each pull: gathering them again for every body walks the closure of the module's check
    /// a number of times the module's size multiplies.
    pub(super) fn mir_ssa_with(
        &mut self,
        owner: &BodyEntityLoc,
        inputs: &CheckInputs,
    ) -> Option<Arc<Bodies>> {
        let cfg = self.checked_mir_with(owner, inputs)?;
        let unit = Unit::Body(owner.clone());
        let held = self.ssas.get(owner);

        if let Some(slot) = held
            && Arc::ptr_eq(&slot.cfg, &cfg)
        {
            self.stats.consulted(Pass::Ssa, &unit, true, true);

            return Some(slot.value.clone());
        }

        self.stats
            .consulted(Pass::Ssa, &unit, held.is_some(), false);

        let started = self.ticking();
        let value = self.guarded(
            |driver| format!("building the SSA form of {}", driver.body_context(owner)),
            || construct_ssa(&cfg),
        );

        self.stats.ran(Pass::Ssa, &unit, self.clock, started);

        let value = Arc::new(value?);

        // An SSA form equal to the one the driver holds is the value it holds ([ADR-0008]).
        //
        // [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
        let value = match self.ssas.get(owner) {
            Some(slot) if *slot.value == *value => {
                self.stats.kept(Pass::Ssa, &unit);

                slot.value.clone()
            },
            _ => value,
        };

        self.ssas.insert(owner.clone(), SsaSlot {
            cfg,
            value: value.clone(),
        });

        Some(value)
    }

    /// The MIR of one body in the CFG form, computed against the inputs of its check.
    fn checked_mir(&mut self, owner: &BodyEntityLoc) -> Option<Arc<Bodies>> {
        let inputs = self.check_inputs(owner.module())?;

        self.checked_mir_with(owner, &inputs)
    }

    /// The MIR of one body in the CFG form, against the inputs of its check already gathered.
    fn checked_mir_with(
        &mut self,
        owner: &BodyEntityLoc,
        inputs: &CheckInputs,
    ) -> Option<Arc<Bodies>> {
        let module = owner.module();

        // A file the parser reported a mistake about is not compiled: a body of it may hold an
        // expression that is not there, and MIR has no meaning for one.
        if self.parse(module.0)?.has_errors() {
            return None;
        }

        let actuals = self.actuals()?;
        let checked = self.checked_with(owner, inputs)?;

        // A body whose check reported a mistake is not lowered ([ADR-0019]): there is no meaning
        // to lower, and codegen never meets an expression whose meaning is a mistake. A warning
        // is not a mistake, and the body stands.
        //
        // [ADR-0019]: ../../docs/adr/0019-mir.md
        if checked
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.error().level().is_error())
        {
            return None;
        }

        // What the driver holds for this body, when its key still says it was built from what
        // this pull read: the value is cloned out of the slot so that the borrow of the table
        // ends before the pass runs.
        let held = self.mirs.get(owner);
        let unit = Unit::Body(owner.clone());
        let held = held
            .filter(|slot| {
                Arc::ptr_eq(&slot.lowered, &inputs.lowered)
                    && Arc::ptr_eq(&slot.resolution, &inputs.resolution)
                    && slot.closure.reads_the_same_as(&inputs.closure)
                    && slot.builtins == inputs.builtins
                    && Arc::ptr_eq(&slot.actuals, &actuals)
                    && entries_are_the_same(&slot.types, &inputs.types)
                    && slot.checked.reads_the_same_as(&checked)
            })
            .map(|slot| slot.value.clone());

        if let Some(value) = held {
            self.stats.consulted(Pass::Mir, &unit, true, true);

            return Some(value);
        }

        self.stats
            .consulted(Pass::Mir, &unit, self.mirs.contains_key(owner), false);

        let body = inputs
            .lowered
            .bodies()
            .iter()
            .find(|body| body.owner() == owner)?;

        // A body the HIR lowering reported a mistake about is not compiled: what it holds is not
        // a body the language means.
        if !body.body().diagnostics.is_empty() {
            return None;
        }

        // The surfaces the check read are handed over whole: the lowering reads the type of the
        // function whose body it lowers --- what a lifted function is --- and the shape of every
        // data type a constructor, a pattern, or a field read names, which may be a data type of
        // another module ([ADR-0040]).
        //
        // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
        let mut deps = CheckDeps::new(inputs.builtins.clone())
            .with_graph(Arc::clone(&self.projects))
            .with_closure(inputs.closure.clone())
            .with_canonical(Arc::clone(&inputs.canonical))
            .with_actuals(actuals.clone());

        for (named, types) in &inputs.types {
            deps = deps.with_types(*named, Arc::clone(types));
        }

        let started = self.ticking();
        let value = self.guarded(
            |driver| format!("lowering {}", driver.body_context(owner)),
            || {
                lower_mir(
                    owner.clone(),
                    inputs.lowered.item_tree(),
                    &body.body().body,
                    &body.body().source_map,
                    &checked.value,
                    &inputs.resolution,
                    &deps,
                )
            },
        );

        self.stats.ran(Pass::Mir, &unit, self.clock, started);

        let value = Arc::new(value?);

        // MIR that ends up equal to the one the driver holds is the one it holds ([ADR-0008]).
        //
        // [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
        let value = match self.mirs.get(owner) {
            Some(slot) if *slot.value == *value => {
                self.stats.kept(Pass::Mir, &unit);

                slot.value.clone()
            },
            _ => value,
        };

        self.mirs.insert(owner.clone(), MirSlot {
            lowered: Arc::clone(&inputs.lowered),
            resolution: Arc::clone(&inputs.resolution),
            closure: inputs.closure.clone(),
            builtins: inputs.builtins.clone(),
            actuals,
            types: inputs.types.clone(),
            checked,
            value: value.clone(),
        });

        Some(value)
    }
}
