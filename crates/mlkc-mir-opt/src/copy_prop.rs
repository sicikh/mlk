//! `copy-prop`: a value that only copies another one is the other one, wherever it is read
//! ([ADR-0042]).
//!
//! The pass substitutes the definitions a body writes as `use` or as a constant, then drops
//! nothing by itself: the definitions it leaves unused are what `dce` removes.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_mir::{Body, Operand, Place, Rvalue, StmtKind};

use crate::rewrite;

/// Propagates the copies and constants of `body` into every read.
pub(crate) fn run(body: &Body) -> Body {
    let substitutions = substitutions(body);

    if substitutions.iter().all(Option::is_none) {
        return body.clone();
    }

    let mut body = body.clone();

    for (_, block) in body.blocks.iter_mut() {
        for stmt in &mut block.stmts {
            let StmtKind::Assign { rvalue, .. } = &mut stmt.kind;

            rewrite::map_rvalue_operands(rvalue, &mut |operand| {
                resolve(operand, &substitutions);
            });
        }

        rewrite::map_terminator_operands(&mut block.term, &mut |operand| {
            resolve(operand, &substitutions);
        });
    }

    body
}

/// What every value defined as a copy or a constant reads instead.
fn substitutions(body: &Body) -> Vec<Option<Operand>> {
    let mut substitutions: Vec<Option<Operand>> = vec![None; body.values.len()];

    for (_, block) in body.blocks.iter() {
        for stmt in &block.stmts {
            let StmtKind::Assign {
                place: Place::Value(value),
                rvalue,
            } = &stmt.kind
            else {
                continue;
            };

            substitutions[value.index()] = match rvalue {
                Rvalue::Use(operand) => Some(operand.clone()),
                Rvalue::Const(constant) => Some(Operand::Const(constant.clone())),
                _ => None,
            };
        }
    }

    substitutions
}

/// Reads an operand through the chain of copies it names.
fn resolve(operand: &mut Operand, substitutions: &[Option<Operand>]) {
    // A valid SSA body orders the definitions, so a chain ends; the bound keeps a malformed
    // body from hanging a pass that promises to be total.
    for _ in 0..=substitutions.len() {
        let Operand::Value(value) = operand else {
            return;
        };
        let Some(substitution) = &substitutions[value.index()] else {
            return;
        };

        *operand = substitution.clone();
    }
}
