//! `lir-dce`: what a body computes and nothing reads is not computed ([ADR-0042]).
//!
//! The pass is the elimination half of the collapsing pass ([`crate::collapse`]): it drops the
//! pure instructions nothing reads, the values nothing defines, and the parameters nothing
//! passes. It runs after the other LIR passes, whose rewrites leave the definitions they made
//! dead behind them.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_lir_wasm::Body;

/// Drops the instructions of `body` that compute a pure value nothing reads.
pub(crate) fn run(body: &Body) -> Body {
    crate::collapse::eliminate(body)
}
