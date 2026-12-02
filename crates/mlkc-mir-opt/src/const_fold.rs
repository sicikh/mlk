//! `const-fold`: an operator over constants is the constant it computes ([ADR-0042]).
//!
//! The operators are the word-level ones of [ADR-0018]: the arithmetic wraps to the 31-bit range
//! of an immediate, and a division whose divisor is zero is no constant at all --- it traps, and
//! the fold leaves it to the machine. The pass also writes a folded value's constant at every
//! read of it, so a chain of operators folds in one run.
//!
//! [adr-0018]: ../../docs/adr/0018-values-as-words.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_mir::{Body, Const, Operand, Place, PrimOp, Rvalue, StmtKind};

use crate::rewrite;

/// Folds the operators of `body` over constants.
pub(crate) fn run(body: &Body) -> Body {
    let mut body = body.clone();

    // Folding a value writes its constant at every read, which may make another operator
    // constant; the loop is the fixed point, and a body has as many folds as it has statements.
    for _ in 0..=body.values.len() {
        let mut folded: Vec<Option<Const>> = vec![None; body.values.len()];
        let mut changed = false;

        for (_, block) in body.blocks.iter_mut() {
            for stmt in &mut block.stmts {
                let StmtKind::Assign {
                    place: Place::Value(value),
                    rvalue,
                } = &mut stmt.kind
                else {
                    continue;
                };

                let constant = match rvalue {
                    Rvalue::Prim { op, args } => fold(*op, args),
                    Rvalue::Use(Operand::Const(constant)) => Some(constant.clone()),
                    _ => None,
                };

                if let Some(constant) = constant {
                    *rvalue = Rvalue::Const(constant.clone());
                    folded[value.index()] = Some(constant);
                    changed = true;
                }
            }
        }

        if !changed {
            break;
        }

        for (_, block) in body.blocks.iter_mut() {
            for stmt in &mut block.stmts {
                let StmtKind::Assign { rvalue, .. } = &mut stmt.kind;

                rewrite::map_rvalue_operands(rvalue, &mut |operand| {
                    let Operand::Value(value) = operand else {
                        return;
                    };

                    if let Some(constant) = &folded[value.index()] {
                        *operand = Operand::Const(constant.clone());
                    }
                });
            }

            rewrite::map_terminator_operands(&mut block.term, &mut |operand| {
                let Operand::Value(value) = operand else {
                    return;
                };

                if let Some(constant) = &folded[value.index()] {
                    *operand = Operand::Const(constant.clone());
                }
            });
        }
    }

    body
}

/// The constant an operator over constants computes, if it computes one.
pub(crate) fn fold(op: PrimOp, args: &[Operand]) -> Option<Const> {
    let constant = |index: usize| {
        match args.get(index) {
            Some(Operand::Const(constant)) => Some(constant),
            _ => None,
        }
    };
    let int = |index: usize| {
        match constant(index) {
            Some(Const::Int(value)) => Some(*value),
            _ => None,
        }
    };
    let boolean = |index: usize| {
        match constant(index) {
            Some(Const::Bool(value)) => Some(*value),
            _ => None,
        }
    };

    // The word of the language is a signed 31-bit integer ([ADR-0018]).
    //
    // [adr-0018]: ../../docs/adr/0018-values-as-words.md
    let wrap = |value: i32| (value << 1) >> 1;

    Some(match op {
        PrimOp::IntAdd => Const::Int(wrap(int(0)?.wrapping_add(int(1)?))),
        PrimOp::IntSub => Const::Int(wrap(int(0)?.wrapping_sub(int(1)?))),
        PrimOp::IntMul => Const::Int(wrap(int(0)?.wrapping_mul(int(1)?))),
        PrimOp::IntDiv => {
            let divisor = int(1)?;

            if divisor == 0 {
                return None;
            }

            Const::Int(wrap(int(0)? / divisor))
        },
        PrimOp::IntNeg => Const::Int(wrap(int(0)?.wrapping_neg())),
        PrimOp::IntEq => Const::Bool(int(0)? == int(1)?),
        PrimOp::IntNe => Const::Bool(int(0)? != int(1)?),
        PrimOp::IntLt => Const::Bool(int(0)? < int(1)?),
        PrimOp::IntLe => Const::Bool(int(0)? <= int(1)?),
        PrimOp::IntGt => Const::Bool(int(0)? > int(1)?),
        PrimOp::IntGe => Const::Bool(int(0)? >= int(1)?),
        PrimOp::BoolAnd => Const::Bool(boolean(0)? && boolean(1)?),
        PrimOp::BoolOr => Const::Bool(boolean(0)? || boolean(1)?),
        PrimOp::BoolEq => Const::Bool(boolean(0)? == boolean(1)?),
        PrimOp::BoolNe => Const::Bool(boolean(0)? != boolean(1)?),
        PrimOp::BoolNot => Const::Bool(!boolean(0)?),
        // A reference constant is not a value of the language the fold may name: the only
        // reference constants are strings, and their identity is not a constant of the source.
        PrimOp::RefEq | PrimOp::StringEq | PrimOp::StringAppend => return None,
        PrimOp::IntToString | PrimOp::StringQuoted => return None,
    })
}

#[cfg(test)]
mod tests {
    use mlkc_hir_ty::Ty;
    use mlkc_mir::{
        Block, BodyBuilder, Const, FunctionLoc, Operand, Place, PrimOp, Rvalue, Stmt, StmtKind,
        Terminator, ValueData,
    };
    use mlkc_span::Span;

    use super::run;

    fn body_of(op: PrimOp, args: Vec<Operand>) -> mlkc_mir::Body {
        let mut builder =
            BodyBuilder::new(FunctionLoc::Entity(crate::test_support::owner()), Ty::Error);
        let value = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![Stmt {
                kind: StmtKind::Assign {
                    place: Place::Value(value),
                    rvalue: Rvalue::Prim { op, args },
                },
                span: Span::dummy(),
            }],
            term: Terminator::Return {
                value: Operand::Value(value),
                span: Span::dummy(),
            },
        });

        builder.finish(entry)
    }

    #[test]
    fn an_arithmetic_operator_over_constants_folds() {
        let body = body_of(PrimOp::IntAdd, vec![
            Operand::Const(Const::Int(2)),
            Operand::Const(Const::Int(3)),
        ]);
        let folded = run(&body);

        assert_eq!(
            mlkc_mir::dump::body(&folded),
            "fun main (entry b0)\n  b0:\n    v0 = const 5\n    return 5\n",
        );
    }

    #[test]
    fn the_range_of_a_word_wraps_the_way_the_interpreter_wraps_it() {
        let body = body_of(PrimOp::IntAdd, vec![
            Operand::Const(Const::Int((1 << 30) - 1)),
            Operand::Const(Const::Int(1)),
        ]);
        let folded = run(&body);

        assert_eq!(
            mlkc_mir::dump::body(&folded),
            "fun main (entry b0)\n  b0:\n    v0 = const -1073741824\n    return -1073741824\n",
        );
    }

    #[test]
    fn a_division_by_zero_is_left_to_trap() {
        let body = body_of(PrimOp::IntDiv, vec![
            Operand::Const(Const::Int(1)),
            Operand::Const(Const::Int(0)),
        ]);
        let folded = run(&body);

        assert_eq!(
            mlkc_mir::dump::body(&folded),
            "fun main (entry b0)\n  b0:\n    v0 = prim int-div(1, 0)\n    return v0\n",
        );
    }

    #[test]
    fn a_value_a_fold_made_constant_is_constant_where_it_is_read() {
        let body = body_of(PrimOp::IntEq, vec![
            Operand::Const(Const::Int(2)),
            Operand::Const(Const::Int(2)),
        ]);
        let folded = run(&body);

        assert_eq!(
            mlkc_mir::dump::body(&folded),
            "fun main (entry b0)\n  b0:\n    v0 = const true\n    return true\n",
        );
    }
}
