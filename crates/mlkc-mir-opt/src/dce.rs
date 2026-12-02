//! `dce`: what a body computes and nothing reads is not computed ([ADR-0042]).
//!
//! The pass removes the statements whose value is pure and unused, the block parameters nothing
//! reads (with the arguments the edges passed to them), and the values that are left with no
//! definition of their own. A statement may be observed and survive without a reader: a call,
//! or a division that may trap. A call whose callee the Thin-LTO phase proved pure is not
//! observed, so a dictionary-free body that calls a pure function for nothing loses the call.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use std::collections::BTreeSet;

use mlkc_la_arena::Arena;
use mlkc_mir::{
    Block, BlockId, Body, Callee, FunctionLoc, Operand, Place, PrimOp, Rvalue, StmtKind,
    Terminator, ValueData, ValueId,
};

use crate::rewrite;

/// Removes the definitions and block parameters of `body` that nothing reads.
pub(crate) fn run(body: &Body, pure: &BTreeSet<FunctionLoc>) -> Body {
    let blocks: Vec<Block> = body.blocks.iter().map(|(_, block)| block.clone()).collect();
    let ids: Vec<BlockId> = body.blocks.iter().map(|(id, _)| id).collect();
    let indices: std::collections::BTreeMap<BlockId, usize> =
        ids.iter().enumerate().map(|(at, id)| (*id, at)).collect();

    // Where a value is defined.
    let definitions = definitions(&blocks, body.values.len());

    // Where a block parameter lives.
    let mut parameters: Vec<Option<(usize, usize)>> = vec![None; body.values.len()];

    for (at, block) in blocks.iter().enumerate() {
        for (index, param) in block.params.iter().enumerate() {
            parameters[param.index()] = Some((at, index));
        }
    }

    let mut live = vec![false; body.values.len()];
    let mut kept: Vec<Vec<bool>> = blocks
        .iter()
        .map(|block| vec![false; block.stmts.len()])
        .collect();
    let mut queue: Vec<ValueId> = Vec::new();

    let mark = |value: ValueId, live: &mut Vec<bool>, queue: &mut Vec<ValueId>| {
        if !live[value.index()] {
            live[value.index()] = true;
            queue.push(value);
        }
    };

    // A parameter of the body is what the ABI defines, and it is kept whatever reads it.
    for param in &body.params {
        mark(*param, &mut live, &mut queue);
    }

    // A terminator always runs: what it reads outside an edge is live.
    for block in &blocks {
        for operand in terminator_reads(&block.term) {
            if let Operand::Value(value) = operand {
                mark(*value, &mut live, &mut queue);
            }
        }
    }

    // An observed statement runs whatever reads its value.
    for (at, block) in blocks.iter().enumerate() {
        for (index, stmt) in block.stmts.iter().enumerate() {
            let StmtKind::Assign { rvalue, .. } = &stmt.kind;

            if observed(rvalue, pure) {
                kept[at][index] = true;

                for operand in rewrite::stmt_operands(stmt) {
                    if let Operand::Value(value) = operand {
                        mark(value, &mut live, &mut queue);
                    }
                }
            }
        }
    }

    // A live value keeps its definition and the parameters of the block it is born in: the
    // edge of every predecessor passes them.
    while let Some(value) = queue.pop() {
        if let Some((at, index)) = definitions[value.index()] {
            if kept[at][index] {
                continue;
            }

            kept[at][index] = true;

            let StmtKind::Assign { rvalue, .. } = &blocks[at].stmts[index].kind;

            let mut operands = Vec::new();

            rewrite::visit_rvalue_operands(rvalue, &mut |operand| operands.push(operand.clone()));

            for operand in operands {
                if let Operand::Value(value) = operand {
                    mark(value, &mut live, &mut queue);
                }
            }

            continue;
        }

        let Some((at, index)) = parameters[value.index()] else {
            continue;
        };

        // The parameter is read, so what every edge passes for it is read too.
        for (from, block) in blocks.iter().enumerate() {
            let targets = targets_of(&block.term);

            for target in targets {
                if target.block != ids[at] {
                    continue;
                }

                let Some(arg) = target.args.get(index) else {
                    continue;
                };

                if let Operand::Value(value) = arg {
                    mark(*value, &mut live, &mut queue);
                }

                let _ = from;
            }
        }
    }

    // A kept statement defines a value, which the arena keeps.
    for (at, block) in blocks.iter().enumerate() {
        for (index, stmt) in block.stmts.iter().enumerate() {
            if !kept[at][index] {
                continue;
            }

            if let StmtKind::Assign {
                place: Place::Value(value),
                ..
            } = &stmt.kind
            {
                mark(*value, &mut live, &mut queue);
            }
        }
    }

    // The parameters a block keeps: the ones something reads.
    let kept_params: Vec<Vec<bool>> = blocks
        .iter()
        .map(|block| {
            block
                .params
                .iter()
                .map(|param| live[param.index()])
                .collect()
        })
        .collect();

    // The value arena: the live values, in the order of the old arena.
    let mut values = Arena::default();
    let mut value_map: Vec<Option<ValueId>> = vec![None; body.values.len()];

    for (id, data) in body.values.iter() {
        if live[id.index()] {
            value_map[id.index()] = Some(values.alloc(ValueData {
                span: data.span,
                ty: data.ty.clone(),
            }));
        }
    }

    let map_value =
        |value: ValueId| value_map[value.index()].expect("a kept instruction to read a kept value");

    // The new block ids exist before the blocks do, because a terminator names them.
    let mut new_blocks = Arena::default();
    let new_ids: Vec<BlockId> = blocks
        .iter()
        .map(|_| {
            new_blocks.alloc(Block {
                params: Vec::new(),
                stmts: Vec::new(),
                term: Terminator::Unreachable {
                    span: mlkc_span::Span::dummy(),
                },
            })
        })
        .collect();

    for (at, block) in blocks.iter().enumerate() {
        let params = block
            .params
            .iter()
            .zip(&kept_params[at])
            .filter(|(_, kept)| **kept)
            .map(|(param, _)| map_value(*param))
            .collect();
        let mut stmts = Vec::with_capacity(block.stmts.len());

        for (index, stmt) in block.stmts.iter().enumerate() {
            if !kept[at][index] {
                continue;
            }

            let mut stmt = stmt.clone();
            let StmtKind::Assign { place, rvalue } = &mut stmt.kind;

            if let Place::Value(value) = place {
                *value = map_value(*value);
            }

            rewrite::map_rvalue_operands(rvalue, &mut |operand| {
                if let Operand::Value(value) = operand {
                    *value = map_value(*value);
                }
            });
            stmts.push(stmt);
        }

        let mut term = block.term.clone();

        // The arguments a dropped parameter of the target took go before the operands are
        // mapped: a dropped argument may read a dropped value.
        keep_edge_args(&mut term, &kept_params, &indices);
        rewrite::map_terminator_targets(&mut term, &mut |block| {
            let Some(at) = indices.get(&block) else {
                return block;
            };

            new_ids[*at]
        });
        rewrite::map_terminator_operands(&mut term, &mut |operand| {
            if let Operand::Value(value) = operand {
                *value = map_value(*value);
            }
        });

        new_blocks[new_ids[at]] = Block {
            params,
            stmts,
            term,
        };
    }

    let entry = new_ids[indices[&body.entry]];
    let params = body.params.iter().map(|param| map_value(*param)).collect();

    let pruned = rewrite::body_from(body, entry, new_blocks, values, params);

    if let Err(invalid) = pruned.validate_ssa() {
        debug_assert!(false, "`dce` produced a body that is not SSA: {invalid}");
    }

    pruned
}

/// Where every statement-defined value is written.
fn definitions(blocks: &[Block], values: usize) -> Vec<Option<(usize, usize)>> {
    let mut definitions = vec![None; values];

    for (at, block) in blocks.iter().enumerate() {
        for (index, stmt) in block.stmts.iter().enumerate() {
            if let StmtKind::Assign {
                place: Place::Value(value),
                ..
            } = &stmt.kind
            {
                definitions[value.index()] = Some((at, index));
            }
        }
    }

    definitions
}

/// The operands a terminator reads outside its edges.
fn terminator_reads(term: &Terminator) -> Vec<&Operand> {
    match term {
        Terminator::Goto { .. } | Terminator::Unreachable { .. } => Vec::new(),
        Terminator::Branch { cond, .. } => vec![cond],
        Terminator::Switch { scrutinee, .. } => vec![scrutinee],
        Terminator::Return { value, .. } => vec![value],
    }
}

/// The edges a terminator has.
fn targets_of(term: &Terminator) -> Vec<&mlkc_mir::BlockTarget> {
    let mut targets = Vec::new();

    match term {
        Terminator::Goto { target, .. } => targets.push(target),
        Terminator::Branch { then_, else_, .. } => {
            targets.push(then_);
            targets.push(else_);
        },
        Terminator::Switch {
            arms, otherwise, ..
        } => {
            for (_, target) in arms {
                targets.push(target);
            }

            targets.push(otherwise);
        },
        Terminator::Return { .. } | Terminator::Unreachable { .. } => {},
    }

    targets
}

/// Drops the arguments an edge passed to parameters the target no longer has.
fn keep_edge_args(
    term: &mut Terminator,
    kept_params: &[Vec<bool>],
    indices: &std::collections::BTreeMap<BlockId, usize>,
) {
    let filter = |target: &mut mlkc_mir::BlockTarget| {
        let Some(at) = indices.get(&target.block) else {
            return;
        };
        let kept = &kept_params[*at];

        if kept.len() != target.args.len() {
            return;
        }

        let mut args = Vec::with_capacity(target.args.len());

        for (arg, kept) in target.args.drain(..).zip(kept) {
            if *kept {
                args.push(arg);
            }
        }

        target.args = args;
    };

    match term {
        Terminator::Goto { target, .. } => filter(target),
        Terminator::Branch { then_, else_, .. } => {
            filter(then_);
            filter(else_);
        },
        Terminator::Switch {
            arms, otherwise, ..
        } => {
            for (_, target) in arms {
                filter(target);
            }

            filter(otherwise);
        },
        Terminator::Return { .. } | Terminator::Unreachable { .. } => {},
    }
}

/// Whether a statement is observed even where nothing reads its value.
pub(crate) fn observed(rvalue: &Rvalue, pure: &BTreeSet<FunctionLoc>) -> bool {
    match rvalue {
        Rvalue::Call {
            callee: Callee::Direct(function),
            ..
        } => !pure.contains(function),
        Rvalue::Call { .. } => true,
        Rvalue::Prim {
            op: PrimOp::IntDiv, ..
        } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use mlkc_hir_ty::Ty;
    use mlkc_mir::{
        Block, BodyBuilder, Callee, Const, FunctionLoc, Operand, Place, PrimOp, Rvalue, Stmt,
        StmtKind, Terminator, ValueData,
    };
    use mlkc_span::Span;

    use super::run;

    #[test]
    fn a_pure_value_nothing_reads_is_dropped() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let unused = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let used = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(unused),
                        rvalue: Rvalue::Prim {
                            op: PrimOp::IntNeg,
                            args: vec![Operand::Const(Const::Int(1))],
                        },
                    },
                    span: Span::dummy(),
                },
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(used),
                        rvalue: Rvalue::Const(Const::Int(2)),
                    },
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: Operand::Value(used),
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);
        let pruned = run(&body, &BTreeSet::new());

        assert_eq!(
            mlkc_mir::dump::body(&pruned),
            "fun main (entry b0)\n  b0:\n    v0 = const 2\n    return v0\n",
        );
    }

    #[test]
    fn a_call_nothing_reads_is_kept_unless_it_is_pure() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let called = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: Place::Value(called),
                    rvalue: Rvalue::Call {
                        callee: Callee::Direct(FunctionLoc::Entity(crate::test_support::owner())),
                        args: Vec::new(),
                    },
                },
                span: Span::dummy(),
            }],
            term: Terminator::Return {
                value: Operand::Const(Const::Unit),
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);
        let kept = run(&body, &BTreeSet::new());

        assert_eq!(kept.blocks[kept.entry].stmts.len(), 1);

        let mut pure = BTreeSet::new();
        pure.insert(FunctionLoc::Entity(crate::test_support::owner()));
        let dropped = run(&body, &pure);

        assert!(dropped.blocks[dropped.entry].stmts.is_empty());
    }

    #[test]
    fn a_block_parameter_nothing_reads_takes_its_argument_with_it() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let passed = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let param = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: Place::Value(passed),
                    rvalue: Rvalue::Const(Const::Int(1)),
                },
                span: Span::dummy(),
            }],
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let next = builder.block(Block {
            params: vec![param],
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Const(Const::Unit),
                span: Span::dummy(),
            },
        });

        *builder.block_mut(entry) = Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: Place::Value(passed),
                    rvalue: Rvalue::Const(Const::Int(1)),
                },
                span: Span::dummy(),
            }],
            term: Terminator::Goto {
                target: mlkc_mir::BlockTarget {
                    block: next,
                    args: vec![Operand::Value(passed)],
                },
                span: Span::dummy(),
            },
        };

        let body = builder.finish(entry);
        let pruned = run(&body, &BTreeSet::new());

        assert!(pruned.blocks[pruned.entry].stmts.is_empty());
        assert!(pruned.blocks.len() == 2);
        // The constant was passed to a parameter nothing reads, so the constant goes too.
        assert_eq!(pruned.values.len(), 0);
    }
}
