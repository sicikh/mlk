//! `lir-devirtualize`: a call through a closure the body built is a direct call of the function
//! the closure holds ([ADR-0042]).
//!
//! MIR's `devirtualize` replaces a method call through a known dictionary by a call of the
//! function value in it. That value is still a closure of the target; this pass is where the
//! machine sees a direct call. Selection writes a function value as
//! `struct.new $closure (ref.func $f)`, and an indirect call reads field 0 of such a closure
//! and calls the code ref. When the closure is the one the body built, the code is `$f`, and
//! the arguments of the call already carry the closure as the environment the machine ABI
//! gives a function value: the indirect call becomes `call $f` with the same arguments.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_lir_wasm::{BlockId, Body, FuncIndex, Op, ValueId};

/// Replaces the calls through a closure the body built by direct calls.
pub(crate) fn run(body: &Body) -> Body {
    let definitions = body.definitions();
    let mut calls: Vec<(BlockId, usize, FuncIndex)> = Vec::new();

    for (block, data) in body.blocks.iter() {
        for (at, inst) in data.insts.iter().enumerate() {
            let Op::CallRef { callee, .. } = &inst.op else {
                continue;
            };

            if let Some(function) = known_function(body, &definitions, *callee) {
                calls.push((block, at, function));
            }
        }
    }

    if calls.is_empty() {
        return body.clone();
    }

    let mut body = body.clone();

    for (block, at, function) in calls {
        let args = match &body.blocks[block].insts[at].op {
            Op::CallRef { args, .. } => args.clone(),
            _ => continue,
        };

        body.blocks[block].insts[at].op = Op::Call { function, args };
    }

    if let Err(invalid) = body.validate() {
        debug_assert!(
            false,
            "`lir-devirtualize` produced a body that is not well-formed: {invalid}",
        );
    }

    body
}

/// The function a code ref names, when the body knows it.
fn known_function(
    body: &Body,
    definitions: &[Option<(BlockId, usize)>],
    value: ValueId,
) -> Option<FuncIndex> {
    let (block, at) = definitions[value.index()]?;

    match &body.blocks[block].insts[at].op {
        // The code ref itself: a call through it is a direct call with the same arguments.
        Op::RefFunc { function } => Some(*function),
        // The code field of a closure the body built: field 0 of a `struct.new` of the
        // function value is the `ref.func` selection wrote.
        Op::StructGet {
            field: 0,
            value: closure,
            ..
        } => {
            let (block, at) = definitions[closure.index()]?;

            match &body.blocks[block].insts[at].op {
                Op::StructNew { fields, .. } if fields.len() == 1 => {
                    let (block, at) = definitions[fields[0].index()]?;

                    match &body.blocks[block].insts[at].op {
                        Op::RefFunc { function } => Some(*function),
                        _ => None,
                    }
                },
                _ => None,
            }
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use mlkc_lir_wasm::{Block, BodyBuilder, Inst, Op, RefTy, Terminator, Ty, ValueData};
    use mlkc_span::Span;

    use super::run;

    #[test]
    fn a_call_of_a_closure_the_body_built_is_a_direct_call() {
        let mut builder = BodyBuilder::new(Ty::I31);
        let parameter = builder.param(ValueData {
            span: Span::dummy(),
            ty: Ty::I31,
        });
        let code = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Ref(RefTy::Type(0)),
        });
        let closure = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Ref(RefTy::Type(1)),
        });
        let field = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Ref(RefTy::Type(0)),
        });
        let result = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::I31,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            insts: vec![
                Inst {
                    value: code,
                    op: Op::RefFunc { function: 7 },
                    span: Span::dummy(),
                },
                Inst {
                    value: closure,
                    op: Op::StructNew {
                        ty: 1,
                        fields: vec![code],
                    },
                    span: Span::dummy(),
                },
                Inst {
                    value: field,
                    op: Op::StructGet {
                        ty: 1,
                        field: 0,
                        value: closure,
                    },
                    span: Span::dummy(),
                },
                Inst {
                    value: result,
                    op: Op::CallRef {
                        signature: 2,
                        callee: field,
                        args: vec![closure, parameter],
                    },
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: result,
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);
        let devirtualized = run(&body);

        assert_eq!(
            mlkc_lir_wasm::dump::body(&devirtualized),
            "lir (entry b0) ret (ref i31)\n  params: v0: (ref i31)\n  b0:\n    v1 = ref.func $7\n    v2 = struct.new #1(v1)\n    v3 = struct.get #1.0 v2\n    v4 = call $7(v2, v0)\n    return v4\n",
        );
    }
}
