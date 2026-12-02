//! `simplify-cfg`: the shape of the graph, made as small as the program allows ([ADR-0042]).
//!
//! The pass removes what cannot be reached, threads a `goto` chain, merges a block into its
//! single successor, and picks the target of a branch whose condition is a constant. It is
//! the pass that cleans up what the SSA construction leaves: an empty block or a branch on a
//! value the folding turned into a constant.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use std::collections::BTreeMap;

use mlkc_la_arena::Arena;
use mlkc_mir::{
    Block, BlockId, Body, Const, Operand, Place, StmtKind, Terminator, ValueData, ValueId,
};

use crate::rewrite;

/// Simplifies the control-flow graph of `body`.
pub(crate) fn run(body: &Body) -> Body {
    let ids: Vec<BlockId> = body.blocks.iter().map(|(id, _)| id).collect();
    let mut blocks: Vec<Option<Block>> =
        body.blocks.iter().map(|(_, it)| Some(it.clone())).collect();

    // One rewrite per turn, on edges recomputed after the last one: a merge or a pick of a
    // branch changes the predecessors the next rewrite reads. The number of rewrites is bounded
    // by the blocks of the body, because every one of them removes a block or a branch.
    while step(&ids, &mut blocks, body.entry).is_some() {}

    compact(body, &blocks)
}

/// One rewrite of the graph, and whether it made one.
fn step(ids: &[BlockId], blocks: &mut [Option<Block>], entry: BlockId) -> Option<()> {
    let predecessors = predecessors(blocks, entry);

    // A branch whose condition is a constant goes where the constant says.
    for block in blocks.iter_mut() {
        let Some(block) = block else {
            continue;
        };

        let target = match &block.term {
            Terminator::Branch {
                cond: Operand::Const(Const::Bool(which)),
                then_,
                else_,
                span,
            } => {
                let target = if *which { then_ } else { else_ };

                Some(Terminator::Goto {
                    target: target.clone(),
                    span: *span,
                })
            },
            Terminator::Switch {
                scrutinee: Operand::Const(constant),
                arms,
                otherwise,
                span,
            } => {
                let target = arms
                    .iter()
                    .find(|(arm, _)| arm == constant)
                    .map_or(otherwise, |(_, target)| target);

                Some(Terminator::Goto {
                    target: target.clone(),
                    span: *span,
                })
            },
            _ => None,
        };

        if let Some(target) = target {
            block.term = target;

            return Some(());
        }
    }

    // A `goto` to a block that only goes somewhere else is the `goto` to where it goes.
    for at in 0..blocks.len() {
        let Some(block) = &blocks[at] else {
            continue;
        };
        let Terminator::Goto { target, .. } = &block.term else {
            continue;
        };

        let to = target.block.index();

        if to >= blocks.len()
            || target.block == entry
            || !target.args.is_empty()
            || predecessors[to].len() != 1
        {
            continue;
        }

        let Some(next) = &blocks[to] else {
            continue;
        };
        let next_params = &next.params;
        let Terminator::Goto {
            target: through, ..
        } = &next.term
        else {
            continue;
        };

        if next_params.is_empty()
            && next.stmts.is_empty()
            && through.args.is_empty()
            && through.block != target.block
        {
            let through = through.clone();
            let block = blocks[at].as_mut().expect("the block to be there");
            block.term = Terminator::Goto {
                target: through,
                span: match &block.term {
                    Terminator::Goto { span, .. } => *span,
                    _ => unreachable!("the terminator is a `goto`"),
                },
            };

            return Some(());
        }
    }

    // A block with one predecessor is the end of that predecessor: its statements join it, and
    // its parameters read what the edge passes.
    for at in 0..blocks.len() {
        let Some(block) = &blocks[at] else {
            continue;
        };
        let Terminator::Goto { target, .. } = &block.term else {
            continue;
        };

        let to = target.block.index();

        if to >= blocks.len()
            || target.block == entry
            || target.block == ids[at]
            || predecessors[to] != [at]
            || !blocks[to].is_some()
        {
            continue;
        }

        let successor = blocks[to].as_ref().expect("the successor to be there");

        if successor.params.len() != target.args.len()
            || target
                .args
                .iter()
                .any(|arg| matches!(arg, Operand::Local(_)))
        {
            continue;
        }

        let substitution: BTreeMap<usize, Operand> = successor
            .params
            .iter()
            .zip(&target.args)
            .map(|(param, arg)| (param.index(), arg.clone()))
            .collect();
        let successor = blocks[to].take().expect("the successor to be there");
        let block = blocks[at].as_mut().expect("the block to be there");

        for mut stmt in successor.stmts {
            let StmtKind::Assign { rvalue, .. } = &mut stmt.kind;

            rewrite::map_rvalue_operands(rvalue, &mut |operand| substitute(operand, &substitution));
            block.stmts.push(stmt);
        }

        let mut term = successor.term;

        rewrite::map_terminator_operands(&mut term, &mut |operand| {
            substitute(operand, &substitution);
        });
        block.term = term;

        return Some(());
    }

    None
}

/// Reads a parameter of a merged block as what the edge passed.
fn substitute(operand: &mut Operand, substitution: &BTreeMap<usize, Operand>) {
    let Operand::Value(value) = operand else {
        return;
    };

    if let Some(replacement) = substitution.get(&value.index()) {
        *operand = replacement.clone();
    }
}

/// The predecessors of every block, by position, among the blocks the entry reaches: a block
/// nothing reaches is no block of the body (`compact` drops it), and an edge from one must not
/// keep a merge or a threading away.
fn predecessors(blocks: &[Option<Block>], entry: BlockId) -> Vec<Vec<usize>> {
    let reachable = reachable_blocks(blocks, entry);
    let mut predecessors = vec![Vec::new(); blocks.len()];

    for (at, block) in blocks.iter().enumerate() {
        if !reachable[at] {
            continue;
        }

        let Some(block) = block else {
            continue;
        };

        for target in rewrite_terminator_targets(&block.term) {
            let to = target.index();

            if to < predecessors.len() {
                predecessors[to].push(at);
            }
        }
    }

    predecessors
}

/// The blocks a path from the entry reaches, by position.
fn reachable_blocks(blocks: &[Option<Block>], entry: BlockId) -> Vec<bool> {
    let mut reachable = vec![false; blocks.len()];
    let mut stack = vec![entry.index()];

    while let Some(at) = stack.pop() {
        if at >= blocks.len() || reachable[at] {
            continue;
        }

        let Some(block) = &blocks[at] else {
            continue;
        };

        reachable[at] = true;

        for target in rewrite_terminator_targets(&block.term) {
            stack.push(target.index());
        }
    }

    reachable
}

/// The blocks a terminator goes to, by position.
fn rewrite_terminator_targets(term: &Terminator) -> Vec<BlockId> {
    let mut targets = Vec::new();

    rewrite::visit_terminator_targets(term, &mut |target| targets.push(target));

    targets
}

/// Builds the body over the blocks that are left: the ids are the order of the old arena, and
/// the values are the ones the kept code defines.
fn compact(body: &Body, blocks: &[Option<Block>]) -> Body {
    // The blocks a path from the entry reaches; a block nothing reaches is no block of the
    // body, whatever the rewrite loop left of it.
    let mut reachable = vec![false; blocks.len()];
    let mut stack = vec![body.entry.index()];

    while let Some(at) = stack.pop() {
        if at >= blocks.len() || reachable[at] {
            continue;
        }

        let Some(block) = &blocks[at] else {
            continue;
        };

        reachable[at] = true;

        for target in rewrite_terminator_targets(&block.term) {
            stack.push(target.index());
        }
    }

    // The blocks the body keeps, in the order of the old arena, and where each of them goes.
    let kept: Vec<usize> = (0..blocks.len())
        .filter(|at| blocks[*at].is_some() && reachable[*at])
        .collect();
    let mut block_map: Vec<Option<usize>> = vec![None; blocks.len()];

    for (new, old) in kept.iter().enumerate() {
        block_map[*old] = Some(new);
    }

    // The values the kept code defines: the parameters of the body, the parameters of kept
    // blocks, and the results of kept statements. The order is the order of the old arena.
    let mut kept_values = vec![false; body.values.len()];

    for param in &body.params {
        kept_values[param.index()] = true;
    }

    for at in &kept {
        let block = blocks[*at].as_ref().expect("a kept block");

        for param in &block.params {
            kept_values[param.index()] = true;
        }

        for stmt in &block.stmts {
            let StmtKind::Assign {
                place: Place::Value(value),
                ..
            } = &stmt.kind
            else {
                continue;
            };

            kept_values[value.index()] = true;
        }
    }

    let mut values = Arena::default();
    let mut value_map: Vec<Option<ValueId>> = vec![None; body.values.len()];

    for (id, data) in body.values.iter() {
        if kept_values[id.index()] {
            value_map[id.index()] = Some(values.alloc(ValueData {
                span: data.span,
                ty: data.ty.clone(),
            }));
        }
    }

    // The new block ids exist before the blocks do, because a terminator names them.
    let mut new_blocks = Arena::default();
    let new_ids: Vec<BlockId> = kept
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
    let mut map_block = |block: BlockId| {
        let at = block.index();

        new_ids[block_map[at].expect("a terminator to name a kept block")]
    };
    let map_value = |value: ValueId| {
        value_map[value.index()].unwrap_or_else(|| {
            panic!(
                "`simplify-cfg` kept a read of `v{}`, which no kept definition writes:\n{}",
                value.index(),
                mlkc_mir::dump::body(body),
            )
        })
    };

    for (new, old) in kept.iter().enumerate() {
        let source = blocks[*old].as_ref().expect("a kept block");
        let params = source
            .params
            .iter()
            .map(|param| map_value(*param))
            .collect();
        let mut stmts = Vec::with_capacity(source.stmts.len());

        for stmt in &source.stmts {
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

        let mut term = source.term.clone();

        rewrite::map_terminator_targets(&mut term, &mut map_block);
        rewrite::map_terminator_operands(&mut term, &mut |operand| {
            if let Operand::Value(value) = operand {
                *value = map_value(*value);
            }
        });

        new_blocks[new_ids[new]] = Block {
            params,
            stmts,
            term,
        };
    }

    let entry = map_block(body.entry);

    let params = body.params.iter().map(|param| map_value(*param)).collect();

    let simplified = rewrite::body_from(body, entry, new_blocks, values, params);

    if let Err(invalid) = simplified.validate_ssa() {
        debug_assert!(
            false,
            "`simplify-cfg` produced a body that is not SSA: {invalid}"
        );
    }

    simplified
}

/// Whether the graph of `body` has a block nothing reaches, which the pass would drop. It is
/// what a test reads of the pass without a dump.
#[cfg(test)]
fn has_unreachable(body: &Body) -> bool {
    let cfg = mlkc_mir::cfg::Cfg::of(body.code());

    cfg.reverse_postorder().len() != body.blocks.len()
}

#[cfg(test)]
mod tests {
    use mlkc_hir_ty::Ty;
    use mlkc_mir::{
        Block, BlockTarget, BodyBuilder, Const, FunctionLoc, Operand, Rvalue, Stmt, StmtKind,
        Terminator, ValueData,
    };
    use mlkc_span::Span;

    use super::{has_unreachable, run};

    #[test]
    fn a_block_nothing_reaches_is_dropped() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Const(Const::Unit),
                span: Span::dummy(),
            },
        });
        builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Const(Const::Unit),
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);

        assert!(has_unreachable(&body));

        let simplified = run(&body);

        assert!(!has_unreachable(&simplified));
        assert_eq!(simplified.blocks.len(), 1);
    }

    #[test]
    fn a_block_with_one_predecessor_is_merged() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let next = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Const(Const::Unit),
                span: Span::dummy(),
            },
        });

        *builder.block_mut(entry) = Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Goto {
                target: BlockTarget {
                    block: next,
                    args: Vec::new(),
                },
                span: Span::dummy(),
            },
        };

        let body = builder.finish(entry);
        let simplified = run(&body);

        assert_eq!(simplified.blocks.len(), 1);
        assert_eq!(simplified.entry.index(), 0);
    }

    #[test]
    fn a_branch_on_a_constant_goes_one_way() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let branch = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let other = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Const(Const::Int(1)),
                span: Span::dummy(),
            },
        });
        let taken = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Const(Const::Int(2)),
                span: Span::dummy(),
            },
        });

        *builder.block_mut(branch) = Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Branch {
                cond: Operand::Const(Const::Bool(true)),
                then_: BlockTarget {
                    block: taken,
                    args: Vec::new(),
                },
                else_: BlockTarget {
                    block: other,
                    args: Vec::new(),
                },
                span: Span::dummy(),
            },
        };

        let body = builder.finish(branch);
        let simplified = run(&body);

        assert_eq!(simplified.blocks.len(), 1);
        assert!(matches!(
            simplified.blocks[simplified.entry].term,
            Terminator::Return {
                value: Operand::Const(Const::Int(2)),
                ..
            },
        ));
    }

    #[test]
    fn a_join_parameter_reads_what_its_edge_passes() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let join = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let param = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let next = builder.block(Block {
            params: vec![param],
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Value(param),
                span: Span::dummy(),
            },
        });

        *builder.block_mut(entry) = Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: mlkc_mir::Place::Value(join),
                    rvalue: Rvalue::Const(Const::Int(3)),
                },
                span: Span::dummy(),
            }],
            term: Terminator::Goto {
                target: BlockTarget {
                    block: next,
                    args: vec![Operand::Value(join)],
                },
                span: Span::dummy(),
            },
        };

        let body = builder.finish(entry);
        let simplified = run(&body);

        assert_eq!(simplified.blocks.len(), 1);
        assert_eq!(
            mlkc_mir::dump::body(&simplified),
            "fun main (entry b0)\n  b0:\n    v0 = const 3\n    return v0\n",
        );
    }

    #[test]
    fn an_unreachable_arm_does_not_keep_a_merge_away() {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let param = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let then_ = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let else_ = builder.block(Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        });
        let join = builder.block(Block {
            params: vec![param],
            stmts: Vec::new(),
            term: Terminator::Return {
                value: Operand::Value(param),
                span: Span::dummy(),
            },
        });

        *builder.block_mut(entry) = Block {
            params: Vec::new(),
            stmts: Vec::new(),
            term: Terminator::Branch {
                cond: Operand::Const(Const::Bool(true)),
                then_: BlockTarget {
                    block: then_,
                    args: Vec::new(),
                },
                else_: BlockTarget {
                    block: else_,
                    args: Vec::new(),
                },
                span: Span::dummy(),
            },
        };

        for arm in [then_, else_] {
            *builder.block_mut(arm) = Block {
                params: Vec::new(),
                stmts: Vec::new(),
                term: Terminator::Goto {
                    target: BlockTarget {
                        block: join,
                        args: vec![Operand::Const(Const::Int(3))],
                    },
                    span: Span::dummy(),
                },
            };
        }

        let body = builder.finish(entry);
        let simplified = run(&body);

        // The arm the constant does not take is not a block of the body, so its edge to the
        // join must not keep the join from becoming the end of the arm that is taken.
        assert_eq!(simplified.blocks.len(), 1);
        assert_eq!(
            mlkc_mir::dump::body(&simplified),
            "fun main (entry b0)\n  b0:\n    return 3\n",
        );
    }
}
