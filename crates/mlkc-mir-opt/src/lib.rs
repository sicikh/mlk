//! The optimizations over MIR: the per-body passes of [ADR-0042], the Thin-LTO analyses, and
//! the inliner that needs a module's call graph ([ADR-0019]).
//!
//! Every pass here is a function of a body or of a set of bodies and of nothing else
//! ([ADR-0009]): no file system, no clock, no global state, and an output that a second run
//! reproduces. The driver decides which of them run and keys the value it holds by the set it
//! ran ([ADR-0042]).
//!
//! [adr-0009]: ../../docs/adr/0009-pass-contract.md
//! [adr-0019]: ../../docs/adr/0019-mir.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use std::{collections::BTreeSet, sync::Arc};

use mlkc_mir::{Bodies, Body, FunctionLoc};

mod const_fold;
mod copy_prop;
mod dce;
mod devirtualize;
mod inline;
mod lto;
mod rewrite;
mod simplify_cfg;

#[cfg(test)]
pub(crate) mod test_support;

pub use crate::{
    inline::{InlineBudget, inline},
    lto::{emptied, purity, reachable},
};

/// One optimization of a body ([ADR-0042]).
///
/// The order of the variants is the order the driver runs them in when the level enables all
/// of them: a copy is propagated before an operator is folded, the folding exposes the constant
/// branches the graph then simplifies, and dead code goes last.
///
/// [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pass {
    /// Replaces a value defined as a copy or a constant by what it copies.
    CopyProp,
    /// Evaluates an operator over constants.
    ConstFold,
    /// Removes unreachable blocks, threads a `goto` chain, merges a block into its successor,
    /// and picks the target of a branch on a constant.
    SimplifyCfg,
    /// Replaces a call through a known dictionary by a call of the function value it holds.
    Devirtualize,
    /// Removes the pure definitions nothing reads and the block parameters nothing reads.
    Dce,
}

impl Pass {
    /// Every pass, in the order the driver runs them.
    pub const ALL: [Pass; 5] = [
        Pass::CopyProp,
        Pass::ConstFold,
        Pass::SimplifyCfg,
        Pass::Devirtualize,
        Pass::Dce,
    ];

    /// The name a host knows the pass by.
    pub const fn name(self) -> &'static str {
        match self {
            Pass::CopyProp => "copy-prop",
            Pass::ConstFold => "const-fold",
            Pass::SimplifyCfg => "simplify-cfg",
            Pass::Devirtualize => "devirtualize",
            Pass::Dce => "dce",
        }
    }
}

/// Runs `passes` over every body of `bodies`, in the order they are given.
///
/// `pure` is what the Thin-LTO phase knows about the calls of the module: a call of a function
/// of the set cannot be observed, and a call whose result nothing reads may go. An empty set
/// makes every call observed, which is what a pass run on its own assumes.
pub fn run(bodies: &Bodies, passes: &[Pass], pure: &BTreeSet<FunctionLoc>) -> Bodies {
    if passes.is_empty() {
        return bodies.clone();
    }

    Bodies {
        bodies: bodies
            .iter()
            .map(|body| {
                let mut optimized = (**body).clone();

                for pass in passes {
                    optimized = match pass {
                        Pass::CopyProp => copy_prop::run(&optimized),
                        Pass::ConstFold => const_fold::run(&optimized),
                        Pass::SimplifyCfg => simplify_cfg::run(&optimized),
                        Pass::Devirtualize => devirtualize::run(&optimized),
                        Pass::Dce => dce::run(&optimized, pure),
                    };
                }

                if let Err(invalid) = optimized.validate_ssa() {
                    debug_assert!(
                        false,
                        "the optimization passes produced a body that is not SSA: {invalid}",
                    );
                }

                Arc::new(optimized)
            })
            .collect(),
    }
}

/// Runs one pass over one body, for a test or a host that wants one pass alone.
pub fn run_one(body: &Body, pass: Pass, pure: &BTreeSet<FunctionLoc>) -> Body {
    let bodies = Bodies {
        bodies: vec![Arc::new(body.clone())],
    };
    let optimized = run(&bodies, &[pass], pure);

    (**optimized.root()).clone()
}
