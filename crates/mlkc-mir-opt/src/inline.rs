//! `inline`: a call of a small function is the body of that function, specialized by the
//! arguments the call passes ([ADR-0042]).
//!
//! The pass is the one optimization that needs a call graph, which a body does not have: it
//! reads every body of a module and replaces the direct calls between them ([ADR-0019]).
//! A call is inlined when the callee is small enough for the level, is not the caller and does
//! not name it, and captures nothing; every call site of such a callee is inlined until the
//! growth budget of the caller is spent.
//!
//! What the call passes is what the callee's parameters read: the callee's body is cloned with
//! fresh ids, the arguments are substituted for the parameters, and every `return` becomes the
//! edge to one continuation block that carries the call's result. The spans of the inlined
//! code are the callee's, so a debugger shows the line the code was written at.
//!
//! [adr-0019]: ../../docs/adr/0019-mir.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use std::{collections::BTreeMap, sync::Arc};

use mlkc_mir::{
    Block, BlockId, BlockTarget, Body, BodyBuilder, Callee, FunctionLoc, LiftedId, Operand, Place,
    Rvalue, Stmt, StmtKind, Terminator, ValueId,
};
use mlkc_span::Span;

use crate::rewrite;

/// How much a level lets the inliner grow a caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InlineBudget {
    /// The most statements a callee may have.
    pub max_statements: usize,
    /// The most blocks a callee may have.
    pub max_blocks: usize,
    /// How many statements of callees one caller may take.
    pub max_growth: usize,
}

/// Inlines the calls of every body of `functions` that fit `budget`.
///
/// The result maps the function of every body the pass changed to the body it became; a body
/// it did not change is absent, so the driver can keep the value it held.
pub fn inline(functions: &[Arc<Body>], budget: InlineBudget) -> BTreeMap<FunctionLoc, Arc<Body>> {
    let by_function: BTreeMap<FunctionLoc, &Arc<Body>> = functions
        .iter()
        .map(|body| (body.function.clone(), body))
        .collect();
    let mut replacements = BTreeMap::new();

    for caller in functions {
        let mut body = Arc::clone(caller);
        let mut remaining = budget.max_growth;

        loop {
            let Some(site) = find(&body, &by_function, budget) else {
                break;
            };
            let callee = by_function[&site.function];
            let cost = statements(callee).max(1);

            if cost > remaining {
                break;
            }

            let inlined = inline_one(&body, &site, callee);

            if let Err(invalid) = inlined.validate_ssa() {
                debug_assert!(false, "`inline` produced a body that is not SSA: {invalid}");

                break;
            }

            if inlined == *body {
                break;
            }

            remaining -= cost;
            body = Arc::new(inlined);
        }

        if *body != **caller {
            replacements.insert(caller.function.clone(), body);
        }
    }

    replacements
}

/// A call the pass may inline.
struct Site {
    /// The block and the statement of the call.
    block: usize,
    stmt: usize,
    /// The value the call writes.
    result: ValueId,
    /// What the call calls.
    function: FunctionLoc,
    /// What the call passes.
    args: Vec<Operand>,
    /// Where the call is written.
    span: Span,
}

/// The first call of `body` that fits the budget, in the order the arena lists it.
fn find(
    body: &Body,
    by_function: &BTreeMap<FunctionLoc, &Arc<Body>>,
    budget: InlineBudget,
) -> Option<Site> {
    for (at, (_, block)) in body.blocks.iter().enumerate() {
        for (index, stmt) in block.stmts.iter().enumerate() {
            let StmtKind::Assign {
                place: Place::Value(result),
                rvalue:
                    Rvalue::Call {
                        callee: Callee::Direct(function),
                        args,
                    },
            } = &stmt.kind
            else {
                continue;
            };

            let Some(callee) = by_function.get(function) else {
                continue;
            };

            if !inlineable(&callee.function)
                || callee.function == body.function
                || !callee.captures.is_empty()
                || captures(callee)
                || callee.params.len() != args.len()
                || !callee.blocks[callee.entry].params.is_empty()
                || callee.blocks.len() > budget.max_blocks
                || statements(callee) > budget.max_statements
                || mentions(callee, &body.function)
            {
                continue;
            }

            return Some(Site {
                block: at,
                stmt: index,
                result: *result,
                function: function.clone(),
                args: args.clone(),
                span: stmt.span,
            });
        }
    }

    None
}

/// Whether a function is called directly and has no environment of its own to carry.
fn inlineable(function: &FunctionLoc) -> bool {
    match function {
        FunctionLoc::Entity(_) => true,
        FunctionLoc::Lifted {
            id: LiftedId::Local(_),
            ..
        } => true,
        FunctionLoc::Lifted { .. } => false,
    }
}

/// Whether the body is the code of a lambda, which a direct call never takes.
fn captures(body: &Body) -> bool {
    body.blocks.iter().any(|(_, block)| {
        block.stmts.iter().any(|stmt| {
            matches!(&stmt.kind, StmtKind::Assign {
                rvalue: Rvalue::Capture { .. },
                ..
            },)
        })
    })
}

/// Whether a body names a function anywhere.
fn mentions(body: &Body, function: &FunctionLoc) -> bool {
    body.blocks.iter().any(|(_, block)| {
        block.stmts.iter().any(|stmt| {
            let StmtKind::Assign { rvalue, .. } = &stmt.kind;

            rewrite::mentions_function(rvalue, function)
        })
    })
}

/// How many statements a body has.
fn statements(body: &Body) -> usize {
    body.blocks.iter().map(|(_, block)| block.stmts.len()).sum()
}

/// Whether the body reads a value anywhere.
fn used(body: &Body, value: ValueId) -> bool {
    let mut used = false;

    for (_, block) in body.blocks.iter() {
        for stmt in &block.stmts {
            let StmtKind::Assign { rvalue, .. } = &stmt.kind;

            rewrite::visit_rvalue_operands(rvalue, &mut |operand| {
                if matches!(operand, Operand::Value(it) if *it == value) {
                    used = true;
                }
            });
        }

        rewrite::visit_terminator_operands(&block.term, &mut |operand| {
            if matches!(operand, Operand::Value(it) if *it == value) {
                used = true;
            }
        });
    }

    used
}

/// Builds the caller over the callee's code and returns it.
fn inline_one(caller: &Body, site: &Site, callee: &Body) -> Body {
    let mut builder = BodyBuilder::new(caller.function.clone(), caller.ty.clone())
        .name(caller.name.clone())
        .param_names(caller.param_names.clone())
        .captures(caller.captures.clone());
    let mut caller_values: Vec<Option<ValueId>> = vec![None; caller.values.len()];

    for param in &caller.params {
        caller_values[param.index()] = Some(builder.param(caller.values[*param].clone()));
    }

    // What the call passes, read as the values of the body being built: an argument is a value
    // of the caller, and the callee's copy of it has to name the caller's new id.
    let args: Vec<Operand> = site
        .args
        .iter()
        .map(|arg| {
            match arg {
                Operand::Value(value) => {
                    Operand::Value(caller_value(
                        &mut builder,
                        &mut caller_values,
                        caller,
                        *value,
                    ))
                },
                operand => operand.clone(),
            }
        })
        .collect();

    // The blocks of the call and of the callee exist before their contents do, because an
    // edge names them.
    let mut caller_blocks: Vec<Option<BlockId>> = vec![None; caller.blocks.len()];

    for (at, (_, block)) in caller.blocks.iter().enumerate() {
        let params = block
            .params
            .iter()
            .map(|param| caller_value(&mut builder, &mut caller_values, caller, *param))
            .collect();

        caller_blocks[at] = Some(builder.block(Block {
            params,
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        }));
    }

    let mut callee_values: Vec<Option<ValueId>> = vec![None; callee.values.len()];
    let mut callee_blocks: Vec<Option<BlockId>> = vec![None; callee.blocks.len()];

    for (at, (_, block)) in callee.blocks.iter().enumerate() {
        let params = block
            .params
            .iter()
            .map(|param| callee_value(&mut builder, &mut callee_values, callee, *param))
            .collect();

        callee_blocks[at] = Some(builder.block(Block {
            params,
            stmts: Vec::new(),
            term: Terminator::Unreachable {
                span: Span::dummy(),
            },
        }));
    }

    let result_used = used(caller, site.result);
    let continuation = builder.block(Block {
        params: Vec::new(),
        stmts: Vec::new(),
        term: Terminator::Unreachable {
            span: Span::dummy(),
        },
    });

    if result_used {
        let data = caller.values[site.result].clone();
        let param = builder.value(data);

        caller_values[site.result.index()] = Some(param);
        builder.block_mut(continuation).params = vec![param];
    }

    // The caller: the statements before the call, the edge into the callee, and every other
    // block as it was.
    for (at, (_, block)) in caller.blocks.iter().enumerate() {
        let id = caller_blocks[at].expect("a block to be allocated");
        let mut stmts = Vec::new();

        let term = if at == site.block {
            for stmt in &block.stmts[..site.stmt] {
                stmts.push(caller_stmt(&mut builder, &mut caller_values, caller, stmt));
            }

            Terminator::Goto {
                target: BlockTarget {
                    block: callee_blocks[callee.entry.index()].expect("the entry to be allocated"),
                    args: Vec::new(),
                },
                span: site.span,
            }
        } else {
            for stmt in &block.stmts {
                stmts.push(caller_stmt(&mut builder, &mut caller_values, caller, stmt));
            }

            caller_term(
                &mut builder,
                &mut caller_values,
                caller,
                &caller_blocks,
                &block.term,
            )
        };

        let block = builder.block_mut(id);
        block.stmts = stmts;
        block.term = term;
    }

    // The continuation: the statements after the call, and the terminator the call's block
    // ended in.
    {
        let block = caller
            .blocks
            .iter()
            .nth(site.block)
            .map(|(_, block)| block)
            .expect("the block of the call");
        let mut stmts = Vec::new();

        for stmt in block.stmts.iter().skip(site.stmt + 1) {
            stmts.push(caller_stmt(&mut builder, &mut caller_values, caller, stmt));
        }

        let term = caller_term(
            &mut builder,
            &mut caller_values,
            caller,
            &caller_blocks,
            &block.term,
        );
        let continuation = builder.block_mut(continuation);
        continuation.stmts = stmts;
        continuation.term = term;
    }

    // The callee: its code with the arguments substituted for its parameters, and every
    // `return` an edge to the continuation.
    for (at, (_, block)) in callee.blocks.iter().enumerate() {
        let id = callee_blocks[at].expect("a block to be allocated");
        let mut stmts = Vec::new();

        for stmt in &block.stmts {
            stmts.push(callee_stmt(
                &mut builder,
                &mut callee_values,
                callee,
                &args,
                stmt,
            ));
        }

        let term = match &block.term {
            Terminator::Return { value, span } => {
                let value = callee_operand(&mut builder, &mut callee_values, callee, &args, value);

                Terminator::Goto {
                    target: BlockTarget {
                        block: continuation,
                        args: if result_used { vec![value] } else { Vec::new() },
                    },
                    span: *span,
                }
            },
            term => {
                callee_term(
                    &mut builder,
                    &mut callee_values,
                    callee,
                    &args,
                    &callee_blocks,
                    term,
                )
            },
        };

        let block = builder.block_mut(id);
        block.stmts = stmts;
        block.term = term;
    }

    let entry = caller_blocks[caller.entry.index()].expect("the entry to be allocated");

    builder.finish(entry)
}

/// The value of the caller a read names, allocated on first use.
fn caller_value(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    caller: &Body,
    value: ValueId,
) -> ValueId {
    if let Some(mapped) = map[value.index()] {
        return mapped;
    }

    let mapped = builder.value(caller.values[value].clone());
    map[value.index()] = Some(mapped);

    mapped
}

/// The value of the callee a read names, allocated on first use.
fn callee_value(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    callee: &Body,
    value: ValueId,
) -> ValueId {
    debug_assert!(
        !callee.params.contains(&value),
        "a parameter of the callee is substituted and not cloned",
    );

    if let Some(mapped) = map[value.index()] {
        return mapped;
    }

    let mapped = builder.value(callee.values[value].clone());
    map[value.index()] = Some(mapped);

    mapped
}

/// What a read of the callee becomes: the argument the call passed, or the cloned value.
fn callee_operand(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    callee: &Body,
    args: &[Operand],
    operand: &Operand,
) -> Operand {
    match operand {
        Operand::Value(value) => {
            match callee.params.iter().position(|param| param == value) {
                Some(index) => args[index].clone(),
                None => Operand::Value(callee_value(builder, map, callee, *value)),
            }
        },
        Operand::Const(_) | Operand::Local(_) => operand.clone(),
    }
}

/// The statement of the caller with its reads mapped.
fn caller_stmt(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    caller: &Body,
    stmt: &Stmt,
) -> Stmt {
    let mut stmt = stmt.clone();
    let StmtKind::Assign { place, rvalue } = &mut stmt.kind;

    if let Place::Value(value) = place {
        *value = caller_value(builder, map, caller, *value);
    }

    rewrite::map_rvalue_operands(rvalue, &mut |operand| {
        if let Operand::Value(value) = operand {
            *value = caller_value(builder, map, caller, *value);
        }
    });

    stmt
}

/// The statement of the callee with its reads substituted.
fn callee_stmt(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    callee: &Body,
    args: &[Operand],
    stmt: &Stmt,
) -> Stmt {
    let mut stmt = stmt.clone();
    let StmtKind::Assign { place, rvalue } = &mut stmt.kind;

    if let Place::Value(value) = place {
        *value = callee_value(builder, map, callee, *value);
    }

    rewrite::map_rvalue_operands(rvalue, &mut |operand| {
        *operand = callee_operand(builder, map, callee, args, operand);
    });

    stmt
}

/// The terminator of the caller with its reads and targets mapped.
fn caller_term(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    caller: &Body,
    blocks: &[Option<BlockId>],
    term: &Terminator,
) -> Terminator {
    let mut term = term.clone();

    rewrite::map_terminator_targets(&mut term, &mut |block| {
        blocks[block.index()].expect("a caller block to be allocated")
    });
    rewrite::map_terminator_operands(&mut term, &mut |operand| {
        if let Operand::Value(value) = operand {
            *value = caller_value(builder, map, caller, *value);
        }
    });

    term
}

/// The terminator of the callee with its reads substituted and its targets mapped.
fn callee_term(
    builder: &mut BodyBuilder,
    map: &mut [Option<ValueId>],
    callee: &Body,
    args: &[Operand],
    blocks: &[Option<BlockId>],
    term: &Terminator,
) -> Terminator {
    let mut term = term.clone();

    rewrite::map_terminator_targets(&mut term, &mut |block| {
        blocks[block.index()].expect("a callee block to be allocated")
    });
    rewrite::map_terminator_operands(&mut term, &mut |operand| {
        *operand = callee_operand(builder, map, callee, args, operand);
    });

    term
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mlkc_hir_ty::Ty;
    use mlkc_mir::{
        Block, BodyBuilder, Callee, Const, FunctionLoc, Operand, Place, Rvalue, Stmt, StmtKind,
        Terminator, ValueData,
    };
    use mlkc_span::Span;

    use super::{InlineBudget, inline};

    fn budget() -> InlineBudget {
        InlineBudget {
            max_statements: 16,
            max_blocks: 4,
            max_growth: 64,
        }
    }

    fn add_one_body(function: FunctionLoc) -> Arc<mlkc_mir::Body> {
        let mut builder = BodyBuilder::new(function, Ty::Error);
        let parameter = builder.param(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let one = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let sum = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(one),
                        rvalue: Rvalue::Const(Const::Int(1)),
                    },
                    span: Span::dummy(),
                },
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(sum),
                        rvalue: Rvalue::Prim {
                            op: mlkc_mir::PrimOp::IntAdd,
                            args: vec![Operand::Value(parameter), Operand::Value(one)],
                        },
                    },
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: Operand::Value(sum),
                span: Span::dummy(),
            },
        });

        Arc::new(builder.finish(entry))
    }

    #[test]
    fn a_call_of_a_small_function_is_its_body() {
        let (caller, callee) = crate::test_support::functions();
        let callee_body = add_one_body(FunctionLoc::Entity(callee));
        let mut builder = BodyBuilder::new(FunctionLoc::Entity(caller), Ty::Error);
        let argument = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let result = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(argument),
                        rvalue: Rvalue::Const(Const::Int(2)),
                    },
                    span: Span::dummy(),
                },
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(result),
                        rvalue: Rvalue::Call {
                            callee: Callee::Direct(callee_body.function.clone()),
                            args: vec![Operand::Value(argument)],
                        },
                    },
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: Operand::Value(result),
                span: Span::dummy(),
            },
        });
        let caller_body = Arc::new(builder.finish(entry));

        let replacements = inline(&[caller_body, callee_body], budget());
        let inlined = replacements.values().next().expect("the caller to change");

        assert!(inlined.validate_ssa().is_ok());
        assert!(
            !inlined.blocks.iter().any(|(_, block)| {
                block.stmts.iter().any(|stmt| {
                    matches!(&stmt.kind, StmtKind::Assign {
                        rvalue: Rvalue::Call { .. },
                        ..
                    },)
                })
            }),
            "the call to be inlined",
        );

        // The call's result is the parameter of the continuation block, and the callee's
        // `return` passes it there.
        let continuation = inlined
            .blocks
            .iter()
            .find(|(_, block)| block.params.len() == 1)
            .map(|(_, block)| block)
            .expect("a continuation block");
        let param = continuation.params[0];
        let returned = continuation.stmts.is_empty()
            && matches!(
                &continuation.term,
                Terminator::Return {
                    value: Operand::Value(value),
                    ..
                } if *value == param
            );

        assert!(returned, "the continuation to return for the call's result");
    }

    #[test]
    fn a_recursive_callee_is_not_inlined() {
        let (caller, callee) = crate::test_support::functions();
        let callee_body = add_one_body(FunctionLoc::Entity(callee.clone()));
        let mut builder = BodyBuilder::new(FunctionLoc::Entity(caller.clone()), Ty::Error);
        let result = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: Place::Value(result),
                    rvalue: Rvalue::Call {
                        callee: Callee::Direct(FunctionLoc::Entity(caller.clone())),
                        args: Vec::new(),
                    },
                },
                span: Span::dummy(),
            }],
            term: Terminator::Return {
                value: Operand::Value(result),
                span: Span::dummy(),
            },
        });
        let caller_body = Arc::new(builder.finish(entry));

        let replacements = inline(&[caller_body, callee_body], budget());

        assert!(replacements.is_empty());
    }
}
