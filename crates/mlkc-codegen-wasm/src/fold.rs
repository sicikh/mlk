//! `lir-const-fold`: an instruction of the target over constant operands is the constant it
//! computes ([ADR-0042]).
//!
//! The instructions are the machine's, and the fold follows the machine's semantics: the
//! arithmetic is the `i32` arithmetic of WASM, and a division that may trap is no constant at
//! all. The pass runs to a fixed point, because folding one instruction makes the value it
//! defines a constant for the next one.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_lir_wasm::{BlockId, Body, Op, ValueId};

/// Folds the instructions of `body` over constants.
pub(crate) fn run(body: &Body) -> Body {
    let mut body = body.clone();

    for _ in 0..=body.values.len() {
        let definitions = body.definitions();
        let constants = constants(&body, &definitions);
        let mut changed = false;

        for (_, block) in body.blocks.iter_mut() {
            for inst in &mut block.insts {
                let Some(constant) = fold(&inst.op, &constants) else {
                    continue;
                };

                inst.op = Op::I32Const(constant);
                changed = true;
            }
        }

        if !changed {
            break;
        }
    }

    if let Err(invalid) = body.validate() {
        debug_assert!(
            false,
            "`lir-const-fold` produced a body that is not well-formed: {invalid}",
        );
    }

    body
}

/// The constant every value is defined as, if it is a constant.
fn constants(body: &Body, definitions: &[Option<(BlockId, usize)>]) -> Vec<Option<i32>> {
    let mut constants = vec![None; body.values.len()];

    for (value, definition) in definitions.iter().enumerate() {
        let Some((block, at)) = definition else {
            continue;
        };

        let constant = match &body.blocks[*block].insts[*at].op {
            Op::I32Const(constant) => *constant,
            _ => continue,
        };

        constants[value] = Some(constant);
    }

    constants
}

/// The constant an instruction over constants computes, if it computes one.
fn fold(op: &Op, constants: &[Option<i32>]) -> Option<i32> {
    let operand = |value: ValueId| constants[value.index()];

    Some(match op {
        Op::I32Eqz(value) => (operand(*value)? == 0) as i32,
        Op::I32Eq(left, right) => (operand(*left)? == operand(*right)?) as i32,
        Op::I32Ne(left, right) => (operand(*left)? != operand(*right)?) as i32,
        Op::I32LtS(left, right) => (operand(*left)? < operand(*right)?) as i32,
        Op::I32LeS(left, right) => (operand(*left)? <= operand(*right)?) as i32,
        Op::I32GtS(left, right) => (operand(*left)? > operand(*right)?) as i32,
        Op::I32GeS(left, right) => (operand(*left)? >= operand(*right)?) as i32,
        Op::I32Add(left, right) => operand(*left)?.wrapping_add(operand(*right)?),
        Op::I32Sub(left, right) => operand(*left)?.wrapping_sub(operand(*right)?),
        Op::I32Mul(left, right) => operand(*left)?.wrapping_mul(operand(*right)?),
        Op::I32DivS(left, right) => {
            let left = operand(*left)?;
            let right = operand(*right)?;

            // The machine traps on a zero divisor and on the one quotient that does not fit.
            if right == 0 || (left == i32::MIN && right == -1) {
                return None;
            }

            left / right
        },
        Op::I32And(left, right) => operand(*left)? & operand(*right)?,
        Op::I32Or(left, right) => operand(*left)? | operand(*right)?,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use mlkc_lir_wasm::{Block, BodyBuilder, Inst, Op, Terminator, Ty, ValueData, ValueId};
    use mlkc_span::Span;

    use super::run;

    fn value(builder: &mut BodyBuilder, ty: Ty) -> ValueId {
        builder.value(ValueData {
            span: Span::dummy(),
            ty,
        })
    }

    #[test]
    fn an_instruction_over_constants_is_its_constant() {
        let mut builder = BodyBuilder::new(Ty::I31);
        let two = value(&mut builder, Ty::I32);
        let three = value(&mut builder, Ty::I32);
        let sum = value(&mut builder, Ty::I32);
        let boxed = value(&mut builder, Ty::I31);
        let entry = builder.block(Block {
            params: Vec::new(),
            insts: vec![
                Inst {
                    value: two,
                    op: Op::I32Const(2),
                    span: Span::dummy(),
                },
                Inst {
                    value: three,
                    op: Op::I32Const(3),
                    span: Span::dummy(),
                },
                Inst {
                    value: sum,
                    op: Op::I32Add(two, three),
                    span: Span::dummy(),
                },
                Inst {
                    value: boxed,
                    op: Op::RefI31(sum),
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: boxed,
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);
        let folded = run(&body);

        assert_eq!(
            mlkc_lir_wasm::dump::body(&folded),
            "lir (entry b0) ret (ref i31)\n  b0:\n    v0 = i32.const 2\n    v1 = i32.const 3\n    v2 = i32.const 5\n    v3 = ref.i31 v2\n    return v3\n",
        );
    }

    #[test]
    fn a_division_by_zero_is_left_to_trap() {
        let mut builder = BodyBuilder::new(Ty::I32);
        let one = value(&mut builder, Ty::I32);
        let zero = value(&mut builder, Ty::I32);
        let quotient = value(&mut builder, Ty::I32);
        let entry = builder.block(Block {
            params: Vec::new(),
            insts: vec![
                Inst {
                    value: one,
                    op: Op::I32Const(1),
                    span: Span::dummy(),
                },
                Inst {
                    value: zero,
                    op: Op::I32Const(0),
                    span: Span::dummy(),
                },
                Inst {
                    value: quotient,
                    op: Op::I32DivS(one, zero),
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: quotient,
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);
        let folded = run(&body);

        assert_eq!(
            mlkc_lir_wasm::dump::body(&folded),
            "lir (entry b0) ret i32\n  b0:\n    v0 = i32.const 1\n    v1 = i32.const 0\n    v2 = i32.div_s v0, v1\n    return v2\n",
        );
    }
}
