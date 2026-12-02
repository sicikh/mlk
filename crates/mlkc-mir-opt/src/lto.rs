//! The Thin-LTO analyses: what a module's call graph says about its functions ([ADR-0005],
//! [ADR-0042]).
//!
//! The phase is the one a per-body pass cannot be: it reads the bodies of a module together,
//! computes which functions cannot be observed, and follows the calls from what the module
//! exports. `dce` then treats a call of a pure function as a value, and the driver empties the
//! bodies nothing can reach.
//!
//! [adr-0005]: ../../docs/adr/0005-compiler-pipeline.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use std::{collections::BTreeSet, sync::Arc};

use mlkc_mir::{
    Block, Body, BodyBuilder, Callee, FunctionLoc, LiftedId, PrimOp, Rvalue, StmtKind, Terminator,
};
use mlkc_span::Span;

/// The functions of `functions` that cannot be observed.
///
/// A function is pure when none of its instructions can trap or print, and every function it
/// calls directly is pure. A call outside the module, an indirect call, and a call through a
/// dictionary are not known to be pure; the analysis starts by assuming every function is pure
/// and removes the ones a body of the module disproves, which is the greatest fixpoint and
/// keeps a cycle of functions that call each other and nothing else pure.
pub fn purity(functions: &[Arc<Body>]) -> BTreeSet<FunctionLoc> {
    let bodies: std::collections::BTreeMap<FunctionLoc, &Arc<Body>> = functions
        .iter()
        .map(|body| (body.function.clone(), body))
        .collect();
    let mut pure: BTreeSet<FunctionLoc> = bodies.keys().cloned().collect();

    loop {
        let mut changed = false;

        for (function, body) in &bodies {
            if !pure.contains(function) || is_pure(body, &pure, &bodies) {
                continue;
            }

            pure.remove(function);
            changed = true;
        }

        if !changed {
            break;
        }
    }

    pure
}

/// Whether a body is pure over the functions already known to be.
fn is_pure(
    body: &Body,
    pure: &BTreeSet<FunctionLoc>,
    bodies: &std::collections::BTreeMap<FunctionLoc, &Arc<Body>>,
) -> bool {
    let statements = body.blocks.iter().flat_map(|(_, block)| &block.stmts);

    for stmt in statements {
        let StmtKind::Assign { rvalue, .. } = &stmt.kind;

        match rvalue {
            Rvalue::Prim {
                op: PrimOp::IntDiv, ..
            } => return false,
            Rvalue::Call {
                callee: Callee::Direct(function),
                ..
            } => {
                if !bodies.contains_key(function) || !pure.contains(function) {
                    return false;
                }
            },
            Rvalue::Call { .. } => return false,
            _ => {},
        }
    }

    true
}

/// The functions a program can call: the roots, and everything they name.
///
/// A direct call, a function value, and a closure the body writes are the edges a body has.
/// A call through a dictionary or through a value is not an edge the analysis can follow: the
/// function values such a call reads are written by some body, and a body that writes one is
/// reachable exactly when it names the function.
pub fn reachable(functions: &[Arc<Body>], roots: &BTreeSet<FunctionLoc>) -> BTreeSet<FunctionLoc> {
    let bodies: std::collections::BTreeMap<FunctionLoc, &Arc<Body>> = functions
        .iter()
        .map(|body| (body.function.clone(), body))
        .collect();
    let mut reachable = BTreeSet::new();
    let mut queue: Vec<FunctionLoc> = Vec::new();

    for root in roots {
        if bodies.contains_key(root) && reachable.insert(root.clone()) {
            queue.push(root.clone());
        }
    }

    while let Some(function) = queue.pop() {
        let Some(body) = bodies.get(&function) else {
            continue;
        };

        let mut named = Vec::new();

        for (_, block) in body.blocks.iter() {
            for stmt in &block.stmts {
                let StmtKind::Assign { rvalue, .. } = &stmt.kind;

                match rvalue {
                    Rvalue::Call {
                        callee: Callee::Direct(function),
                        ..
                    }
                    | Rvalue::Function { function } => named.push(function.clone()),
                    Rvalue::Closure { lambda, .. } => {
                        named.push(FunctionLoc::Lifted {
                            origin: body.origin().clone(),
                            id: LiftedId::Lambda(*lambda),
                        })
                    },
                    _ => {},
                }
            }
        }

        for function in named {
            if bodies.contains_key(&function) && reachable.insert(function.clone()) {
                queue.push(function);
            }
        }
    }

    reachable
}

/// The body a function nothing reaches keeps: its ABI, and one block that traps.
///
/// A function index of a module cannot move, so a function the program cannot call keeps its
/// place and its signature; what it loses is the code, which the encoder would otherwise
/// write, and the types that code named, which the layout would otherwise plan.
pub fn emptied(body: &Body) -> Body {
    let mut builder = BodyBuilder::new(body.function.clone(), body.ty.clone())
        .name(body.name.clone())
        .param_names(body.param_names.clone())
        .captures(body.captures.clone());

    for param in &body.params {
        builder.param(body.values[*param].clone());
    }

    let entry = builder.block(Block {
        params: Vec::new(),
        stmts: Vec::new(),
        term: Terminator::Unreachable {
            span: Span::dummy(),
        },
    });

    builder.finish(entry)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mlkc_hir_ty::Ty;
    use mlkc_mir::{
        Block, BodyBuilder, Callee, FunctionLoc, Operand, Place, PrimOp, Rvalue, Stmt, StmtKind,
        Terminator, ValueData,
    };
    use mlkc_span::Span;

    use super::{emptied, purity, reachable};

    fn function_body(
        function: FunctionLoc,
        call: Option<FunctionLoc>,
        division: bool,
    ) -> Arc<mlkc_mir::Body> {
        let mut builder = BodyBuilder::new(function, Ty::Error);
        let result = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let rvalue = if let Some(callee) = call {
            Rvalue::Call {
                callee: Callee::Direct(callee),
                args: Vec::new(),
            }
        } else if division {
            Rvalue::Prim {
                op: PrimOp::IntDiv,
                args: vec![
                    Operand::Const(mlkc_mir::Const::Int(1)),
                    Operand::Const(mlkc_mir::Const::Int(0)),
                ],
            }
        } else {
            Rvalue::Const(mlkc_mir::Const::Unit)
        };
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: Place::Value(result),
                    rvalue,
                },
                span: Span::dummy(),
            }],
            term: Terminator::Return {
                value: Operand::Value(result),
                span: Span::dummy(),
            },
        });

        Arc::new(builder.finish(entry))
    }

    #[test]
    fn a_function_that_divides_is_not_pure() {
        let function = FunctionLoc::Entity(crate::test_support::owner());
        let body = function_body(function.clone(), None, true);
        let pure = purity(&[body]);

        assert!(!pure.contains(&function));
    }

    #[test]
    fn a_cycle_of_calls_without_an_effect_is_pure() {
        let (caller, callee) = crate::test_support::functions();
        let caller = FunctionLoc::Entity(caller);
        let callee = FunctionLoc::Entity(callee);
        let pure = purity(&[
            function_body(caller.clone(), Some(callee.clone()), false),
            function_body(callee.clone(), Some(caller.clone()), false),
        ]);

        assert!(pure.contains(&caller));
        assert!(pure.contains(&callee));
    }

    #[test]
    fn an_unreachable_function_is_not_reachable() {
        let (caller, callee) = crate::test_support::functions();
        let caller = FunctionLoc::Entity(caller);
        let callee = FunctionLoc::Entity(callee);
        let functions = vec![
            function_body(caller.clone(), None, false),
            function_body(callee.clone(), None, false),
        ];
        let roots = [caller.clone()].into_iter().collect();
        let reachable = reachable(&functions, &roots);

        assert!(reachable.contains(&caller));
        assert!(!reachable.contains(&callee));
    }

    #[test]
    fn a_function_a_root_names_is_reachable() {
        let (caller, callee) = crate::test_support::functions();
        let caller = FunctionLoc::Entity(caller);
        let callee = FunctionLoc::Entity(callee);
        let functions = vec![
            function_body(caller.clone(), Some(callee.clone()), false),
            function_body(callee.clone(), None, false),
        ];
        let roots = [caller.clone()].into_iter().collect();
        let reachable = reachable(&functions, &roots);

        assert!(reachable.contains(&callee));
    }

    #[test]
    fn an_emptied_body_keeps_its_parameters_and_traps() {
        let function = FunctionLoc::Entity(crate::test_support::owner());
        let body = function_body(function.clone(), None, false);
        let empty = emptied(&body);

        assert!(empty.validate_ssa().is_ok());
        assert_eq!(empty.params.len(), body.params.len());
        assert!(matches!(
            empty.blocks[empty.entry].term,
            Terminator::Unreachable { .. },
        ));
    }
}
