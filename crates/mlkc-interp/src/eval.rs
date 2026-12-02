//! Running one body: the evaluation loop of the interpreter.
//!
//! A call makes a frame and runs the entry block; a block runs its statements and then its
//! terminator; an edge evaluates its arguments before it stores any of them, the way the WASM
//! back end does ([ADR-0020][adr-0020]). Nothing of the loop depends on which form of MIR it
//! reads ([ADR-0019][adr-0019]): a value and a slot are two cases of the same operand.
//!
//! [adr-0019]: ../../docs/adr/0019-mir.md
//! [adr-0020]: ../../docs/adr/0020-wasm-backend.md

use std::{fmt, sync::Arc};

use mlkc_hir_def::{BodyLoc, EntityLoc, FunctionLoc, ItemLocLike};
use mlkc_mir::{
    BlockTarget, Callee, CodeRef, Const, FunctionLoc as MirFunctionLoc, LiftedId, Operand, Place,
    PrimOp, Rvalue, Stmt, StmtKind, Terminator,
};
use mlkc_span::Span;

use crate::{Closure, DataValue, Extern, Program, Value};

/// The functions of the program that are not written in it.
///
/// A host is what the interpreter asks for an extern function: the tests collect what a program
/// prints, and a real host --- a process, a browser --- does what the name says.
pub trait Host {
    /// Calls `function` with `args`, in the order they are passed, and reads the word back.
    ///
    /// `function` is the canonical name of [ADR-0021][adr-0021], so a host that implements
    /// `print-int` of `std::runtime` sees the whole name and cannot confuse it with the
    /// `print-int` of another module.
    ///
    /// # Errors
    ///
    /// Returns a [`Trap`] when the host cannot carry the call out:
    /// a function it does not implement,
    /// arguments it refuses,
    /// or a fault of the function it runs.
    /// The interpreter ends the run with the trap the host reports.
    ///
    /// [adr-0021]: ../../docs/adr/0021-translation-units.md
    fn call(&mut self, function: &Extern, args: &[Value]) -> Result<Value, Trap>;
}

/// What stopped a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trap {
    /// The program divided an immediate by zero.
    DivideByZero {
        /// Where the operator is written.
        span: Span,
    },
    /// The program reached a terminator that is not meant to be reached.
    Unreachable {
        /// Where the terminator is written.
        span: Span,
    },
    /// The program read a value or a slot that was not written on the way to it.
    ///
    /// A body that does this breaks the invariants of MIR, so this is a bug of the stages before
    /// the interpreter and not a state a program reaches.
    Uninitialized {
        /// Where the read is written.
        span: Span,
    },
    /// The program called a function that is neither written in it nor declared external.
    MissingBody {
        /// The function.
        function: MirFunctionLoc,
    },
    /// The interpreter does not run the construct yet.
    Unsupported {
        /// What the construct is, as a phrase a person reads: "a string constant".
        what: &'static str,
        /// Where it is written.
        span: Span,
    },
    /// The host refused the call of an external function.
    Host {
        /// What the host reported.
        message: String,
    },
}

impl Trap {
    /// A mistake the host reports about the program.
    pub fn host(message: impl Into<String>) -> Self {
        Self::Host {
            message: message.into(),
        }
    }
}

impl fmt::Display for Trap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivideByZero { .. } => f.write_str("the program divided by zero"),
            Self::Unreachable { .. } => {
                f.write_str("the program reached a terminator it cannot reach")
            },
            Self::Uninitialized { .. } => {
                f.write_str("the program read a word that was not written")
            },
            Self::MissingBody { function } => {
                let name = match function {
                    MirFunctionLoc::Entity(entity) => {
                        entity
                            .item
                            .name()
                            .map_or_else(|| format!("{:?}", entity.item), ToString::to_string)
                    },
                    MirFunctionLoc::Lifted {
                        id: LiftedId::Local(local),
                        ..
                    } => format!("{local:?}"),
                    MirFunctionLoc::Lifted {
                        id: LiftedId::LocalImplMember(member),
                        ..
                    } => format!("{member:?}"),
                    MirFunctionLoc::Lifted {
                        id: LiftedId::Lambda(lambda),
                        ..
                    } => format!("lambda#{}", lambda.index()),
                };

                write!(
                    f,
                    "the program called `{name}`, which has no body and no host"
                )
            },
            Self::Unsupported { what, .. } => {
                write!(f, "the interpreter does not run {what} yet")
            },
            Self::Host { message } => write!(f, "the host refused a call: {message}"),
        }
    }
}

impl std::error::Error for Trap {}

/// Runs `function` with `args`, and gives back the word it returns.
///
/// The body is looked up in `program`, and a function the program does not write is asked of
/// `host` ([`Host`]).
///
/// # Errors
///
/// Returns a [`Trap`] when the program stops:
/// it divides by an immediate zero,
/// reaches a terminator that is not meant to be reached,
/// calls a function the program does not write and no host implements,
/// or runs a construct the interpreter does not implement yet.
/// A host that refuses a call of an extern function stops the run with its own trap,
/// and an [`Trap::Uninitialized`] read means the body broke the invariant of MIR
/// before the interpreter reached it.
///
/// # Panics
///
/// Panics when the number of arguments is not the number of parameters of the body, or when an
/// edge passes a number of arguments its target does not take: a body whose meaning this is
/// breaks the invariants of MIR, and the stages before the interpreter promise them.
pub fn run(
    program: &Program,
    function: &EntityLoc<FunctionLoc>,
    args: &[Value],
    host: &mut dyn Host,
) -> Result<Value, Trap> {
    let function = MirFunctionLoc::Entity(mlkc_hir_def::EntityLoc {
        module: function.module,
        item: BodyLoc::Function(function.item.clone()),
    });

    Interpreter { program, host }.call(&function, args)
}

/// One run: the program it reads, and the host it asks.
struct Interpreter<'a> {
    program: &'a Program,
    host: &'a mut dyn Host,
}

/// The words of one call: the values of the SSA form, and the slots of the CFG form.
///
/// A read of a word that was not written is a trap and not a panic: the interpreter checks the
/// invariant the same way the verifier states it, and reports the place it met.
struct Frame {
    /// The function being run: what a closure created here is code of, and how a name of a
    /// function of the module is addressed.
    function: MirFunctionLoc,
    /// What the lambda being run captured; empty for a function that is not a lambda.
    captures: Vec<Value>,
    values: Vec<Option<Value>>,
    locals: Vec<Option<Value>>,
}

impl<'a> Interpreter<'a> {
    /// Calls a function of the program, or the host of an extern one.
    ///
    /// A function the program does not write is one a host implements, which can only be an
    /// entity of the project: a lambda and a function declared in a `local` are written in the
    /// program that declares the body around them ([ADR-0021][adr-0021]).
    ///
    /// [adr-0021]: ../../docs/adr/0021-translation-units.md
    fn call(&mut self, function: &MirFunctionLoc, args: &[Value]) -> Result<Value, Trap> {
        let Some(body) = self.program.body(function) else {
            if let Some(entity) = entity_of(function)
                && let Some(external) = self.program.external(&entity)
            {
                return self.host.call(external, args);
            }

            return Err(Trap::MissingBody {
                function: function.clone(),
            });
        };

        let body = Arc::clone(body);

        self.eval_code(body.code(), function, &[], args)
    }

    /// Calls a closure: the code of the function it is of, entered with what it captured
    /// ([ADR-0026]).
    ///
    /// [adr-0026]: ../../docs/adr/0026-closure-representation.md
    fn call_closure(&mut self, closure: &Closure, args: &[Value]) -> Result<Value, Trap> {
        let Some(body) = self.program.body(&closure.function) else {
            return Err(Trap::MissingBody {
                function: closure.function.clone(),
            });
        };

        let body = Arc::clone(body);

        self.eval_code(body.code(), &closure.function, &closure.captures, args)
    }

    /// Runs one function and gives back the word it returns.
    ///
    /// `function` is the function the code is; the captures are what the lambda being run
    /// captured, and are empty for a function that is not one.
    fn eval_code(
        &mut self,
        code: CodeRef<'_>,
        function: &MirFunctionLoc,
        captures: &[Value],
        args: &[Value],
    ) -> Result<Value, Trap> {
        assert_eq!(
            args.len(),
            code.params.len(),
            "a call passes one word per parameter of the code",
        );

        let mut frame = Frame {
            function: function.clone(),
            captures: captures.to_vec(),
            values: vec![None; code.values.len()],
            locals: vec![None; code.locals.len()],
        };

        for (parameter, argument) in code.params.iter().zip(args) {
            frame.values[parameter.index()] = Some(argument.clone());
        }

        let mut block = code.entry;

        loop {
            let data = &code.blocks[block];

            for stmt in &data.stmts {
                self.stmt(&mut frame, stmt)?;
            }

            match &data.term {
                Terminator::Goto { target, span } => {
                    self.edge(code, &mut frame, target, *span)?;
                    block = target.block;
                },
                Terminator::Branch {
                    cond,
                    then_,
                    else_,
                    span,
                } => {
                    let cond = self.operand(&frame, cond, *span)?;
                    let target = if cond.truth() { then_ } else { else_ };

                    self.edge(code, &mut frame, target, *span)?;
                    block = target.block;
                },
                Terminator::Switch {
                    scrutinee,
                    arms,
                    otherwise,
                    span,
                } => {
                    let scrutinee = self.operand(&frame, scrutinee, *span)?;
                    let payload = immediate(&scrutinee, *span)?;
                    let mut target = otherwise;

                    for (constant, arm) in arms {
                        if constant_payload(constant, *span)? == payload {
                            target = arm;
                            break;
                        }
                    }

                    self.edge(code, &mut frame, target, *span)?;
                    block = target.block;
                },
                Terminator::Return { value, span } => {
                    return self.operand(&frame, value, *span);
                },
                Terminator::Unreachable { span } => {
                    return Err(Trap::Unreachable { span: *span });
                },
            }
        }
    }

    /// Runs one statement: computes what it reads, and writes it where it says.
    fn stmt(&mut self, frame: &mut Frame, stmt: &Stmt) -> Result<(), Trap> {
        let StmtKind::Assign { place, rvalue } = &stmt.kind;

        let word = match rvalue {
            Rvalue::Use(operand) => self.operand(frame, operand, stmt.span)?,
            Rvalue::Const(constant) => constant_value(constant, stmt.span)?,
            Rvalue::Prim { op, args } => {
                let args = self.operands(frame, args, stmt.span)?;

                self.prim(*op, &args, stmt.span)?
            },
            Rvalue::Call { callee, args } => {
                let args = self.operands(frame, args, stmt.span)?;

                self.callee(frame, callee, &args, stmt.span)?
            },
            // A closure is code plus the words it captured, and `Capture` reads one of them
            // ([ADR-0026][adr-0026]): the code is the lambda the body wrote, which MIR lifted
            // into a function of the module, and the words are the operands, which are read the
            // way every other rvalue reads its own.
            //
            // [adr-0026]: ../../docs/adr/0026-closure-representation.md
            Rvalue::Closure { lambda, captures } => {
                let captures = self.operands(frame, captures, stmt.span)?;

                Value::Closure(Arc::new(Closure {
                    function: MirFunctionLoc::Lifted {
                        origin: frame.function.origin().clone(),
                        id: LiftedId::Lambda(*lambda),
                    },
                    captures,
                }))
            },
            Rvalue::Capture { index } => {
                let index = *index as usize;

                assert!(
                    index < frame.captures.len(),
                    "a capture the lambda did not take",
                );

                frame.captures[index].clone()
            },
            // A data value is the constructor it was built with and its full fields
            // ([ADR-0040][adr-0040]); the representation is the back end's business.
            //
            // [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
            Rvalue::Dictionary { fields, .. } => {
                let fields = self.operands(frame, fields, stmt.span)?;

                Value::Dictionary(Arc::new(fields))
            },
            Rvalue::DictionaryField {
                dictionary, index, ..
            } => {
                let dictionary = self.operand(frame, dictionary, stmt.span)?;
                let Value::Dictionary(fields) = dictionary else {
                    panic!("a field read of a value that is not a dictionary");
                };

                fields
                    .get(*index as usize)
                    .cloned()
                    .unwrap_or_else(|| panic!("a dictionary field the dictionary does not have"))
            },
            Rvalue::Function { function } => {
                Value::Closure(Arc::new(Closure {
                    function: function.clone(),
                    captures: Vec::new(),
                }))
            },
            Rvalue::Data {
                data,
                constructor,
                fields,
            } => {
                let fields = self.operands(frame, fields, stmt.span)?;

                Value::Data(Arc::new(DataValue {
                    data: data.clone(),
                    constructor: *constructor,
                    fields,
                }))
            },
            Rvalue::Field {
                data,
                constructor,
                field,
                value,
            } => {
                let value = self.operand(frame, value, stmt.span)?;
                let Value::Data(value) = value else {
                    panic!("a field read of a value that is not a data value");
                };

                assert!(
                    &value.data == data,
                    "a field read of a value of another data type",
                );

                if let Some(wanted) = constructor {
                    assert!(
                        value.constructor == *wanted,
                        "a field read of a constructor the value was not built with",
                    );
                }

                value.fields[*field as usize].clone()
            },
            Rvalue::IsConstructor {
                data,
                constructor,
                value,
            } => {
                let value = self.operand(frame, value, stmt.span)?;
                let Value::Data(value) = value else {
                    panic!("a tag test of a value that is not a data value");
                };

                assert!(
                    &value.data == data,
                    "a tag test of a value of another data type",
                );

                Value::Bool(value.constructor == *constructor)
            },
        };

        match place {
            Place::Value(value) => frame.values[value.index()] = Some(word),
            Place::Local(local) => frame.locals[local.index()] = Some(word),
        }

        Ok(())
    }

    /// Runs one operator over the words its operands give.
    fn prim(&self, op: PrimOp, args: &[Value], span: Span) -> Result<Value, Trap> {
        use PrimOp::{
            BoolAnd, BoolEq, BoolNe, BoolNot, BoolOr, IntAdd, IntDiv, IntEq, IntGe, IntGt, IntLe,
            IntLt, IntMul, IntNe, IntNeg, IntSub, IntToString, RefEq, StringAppend, StringEq,
            StringQuoted,
        };

        match op {
            IntAdd | IntSub | IntMul | IntDiv | IntEq | IntNe | IntLt | IntLe | IntGt | IntGe => {
                let [left, right] = args else {
                    return Err(Trap::Unsupported {
                        what: "a binary operator with not two operands",
                        span,
                    });
                };

                let left = immediate(left, span)?;
                let right = immediate(right, span)?;

                match op {
                    IntAdd => Ok(Value::Int(wrap(left.wrapping_add(right)))),
                    IntSub => Ok(Value::Int(wrap(left.wrapping_sub(right)))),
                    IntMul => Ok(Value::Int(wrap(left.wrapping_mul(right)))),
                    IntDiv if right == 0 => Err(Trap::DivideByZero { span }),
                    IntDiv => Ok(Value::Int(wrap(left / right))),
                    IntEq => Ok(Value::Bool(left == right)),
                    IntNe => Ok(Value::Bool(left != right)),
                    IntLt => Ok(Value::Bool(left < right)),
                    IntLe => Ok(Value::Bool(left <= right)),
                    IntGt => Ok(Value::Bool(left > right)),
                    IntGe => Ok(Value::Bool(left >= right)),
                    _ => unreachable!("the arm above fixes the operators"),
                }
            },
            IntNeg | BoolNot => {
                let [operand] = args else {
                    return Err(Trap::Unsupported {
                        what: "a unary operator with not one operand",
                        span,
                    });
                };

                let operand = immediate(operand, span)?;

                if op == IntNeg {
                    Ok(Value::Int(wrap(operand.wrapping_neg())))
                } else {
                    Ok(Value::Bool(operand == 0))
                }
            },
            BoolAnd | BoolOr | BoolEq | BoolNe => {
                let [left, right] = args else {
                    return Err(Trap::Unsupported {
                        what: "a binary operator with not two operands",
                        span,
                    });
                };

                let left = immediate(left, span)? != 0;
                let right = immediate(right, span)? != 0;

                match op {
                    BoolAnd => Ok(Value::Bool(left && right)),
                    BoolOr => Ok(Value::Bool(left || right)),
                    BoolEq => Ok(Value::Bool(left == right)),
                    BoolNe => Ok(Value::Bool(left != right)),
                    _ => unreachable!("the arm above fixes the operators"),
                }
            },
            StringEq => {
                let [left, right] = args else {
                    return Err(Trap::Unsupported {
                        what: "a binary operator with not two operands",
                        span,
                    });
                };

                Ok(Value::Bool(string(left, span)? == string(right, span)?))
            },
            StringAppend => {
                let [left, right] = args else {
                    return Err(Trap::Unsupported {
                        what: "a binary operator with not two operands",
                        span,
                    });
                };
                let left = string(left, span)?;
                let right = string(right, span)?;

                Ok(Value::String(Arc::from(format!("{left}{right}"))))
            },
            IntToString => {
                let [operand] = args else {
                    return Err(Trap::Unsupported {
                        what: "a unary operator with not one operand",
                        span,
                    });
                };
                let operand = immediate(operand, span)?;

                Ok(Value::String(Arc::from(operand.to_string())))
            },
            StringQuoted => {
                let [operand] = args else {
                    return Err(Trap::Unsupported {
                        what: "a unary operator with not one operand",
                        span,
                    });
                };

                Ok(Value::String(Arc::from(quote(string(operand, span)?))))
            },
            RefEq => {
                let [left, right] = args else {
                    return Err(Trap::Unsupported {
                        what: "a binary operator with not two operands",
                        span,
                    });
                };

                // Two immediates are the same word when their payloads are: `ref.eq` of the WASM
                // back end compares references, and an immediate is its payload.
                let left = immediate(left, span)?;
                let right = immediate(right, span)?;

                Ok(Value::Bool(left == right))
            },
        }
    }

    /// Calls what a callee says, and gives back the word it returns.
    fn callee(
        &mut self,
        frame: &Frame,
        callee: &Callee,
        args: &[Value],
        span: Span,
    ) -> Result<Value, Trap> {
        match callee {
            Callee::Direct(function) => self.call(function, args),
            Callee::Indirect(operand) => {
                let callee = self.operand(frame, operand, span)?;

                let Value::Closure(closure) = callee else {
                    return Err(Trap::Unsupported {
                        what: "a call of a value that is not a closure",
                        span,
                    });
                };

                self.call_closure(&closure, args)
            },
            Callee::Dictionary {
                dictionary, index, ..
            } => {
                let dictionary = self.operand(frame, dictionary, span)?;
                let Value::Dictionary(fields) = dictionary else {
                    return Err(Trap::Unsupported {
                        what: "a method of a value that is not a dictionary",
                        span,
                    });
                };
                let Some(field) = fields.get(*index as usize).cloned() else {
                    return Err(Trap::Unsupported {
                        what: "a method the dictionary does not have",
                        span,
                    });
                };
                let Value::Closure(closure) = field else {
                    return Err(Trap::Unsupported {
                        what: "a dictionary field that is not a function",
                        span,
                    });
                };

                self.call_closure(&closure, args)
            },
        }
    }

    /// Emits an edge: every argument first, then the parameters of the target.
    fn edge(
        &mut self,
        code: CodeRef<'_>,
        frame: &mut Frame,
        target: &BlockTarget,
        span: Span,
    ) -> Result<(), Trap> {
        let mut args = Vec::with_capacity(target.args.len());

        for argument in &target.args {
            args.push(self.operand(frame, argument, span)?);
        }

        let params = &code.blocks[target.block].params;

        assert_eq!(
            params.len(),
            args.len(),
            "an edge passes one word per parameter of its target",
        );

        // The arguments were evaluated before this loop, so an edge that permutes the parameters
        // of its target reads every argument before it writes any of them, as the back end does.
        for (param, argument) in params.iter().zip(args) {
            frame.values[param.index()] = Some(argument);
        }

        Ok(())
    }

    /// Reads an operand as the word it is.
    fn operand(&self, frame: &Frame, operand: &Operand, span: Span) -> Result<Value, Trap> {
        match operand {
            Operand::Value(value) => {
                frame.values[value.index()]
                    .clone()
                    .ok_or(Trap::Uninitialized { span })
            },
            Operand::Local(local) => {
                frame.locals[local.index()]
                    .clone()
                    .ok_or(Trap::Uninitialized { span })
            },
            Operand::Const(constant) => constant_value(constant, span),
        }
    }

    /// Reads every operand of a call or an operator, in the order they are passed.
    fn operands(
        &self,
        frame: &Frame,
        operands: &[Operand],
        span: Span,
    ) -> Result<Vec<Value>, Trap> {
        operands
            .iter()
            .map(|operand| self.operand(frame, operand, span))
            .collect()
    }
}

/// The entity a function is, where it is one: the body of an entity with a function ABI, and
/// not a lifted function and not the body of a constant.
fn entity_of(function: &MirFunctionLoc) -> Option<EntityLoc<FunctionLoc>> {
    let MirFunctionLoc::Entity(owner) = function else {
        return None;
    };
    let BodyLoc::Function(loc) = &owner.item else {
        return None;
    };

    Some(EntityLoc {
        module: owner.module,
        item: loc.clone(),
    })
}

/// The word a constant is.
fn constant_value(constant: &Const, _span: Span) -> Result<Value, Trap> {
    match constant {
        Const::Int(value) => Ok(Value::Int(*value)),
        Const::Bool(value) => Ok(Value::Bool(*value)),
        Const::Unit => Ok(Value::Unit),
        Const::Str(value) => Ok(Value::String(Arc::from(&**value))),
    }
}

/// The payload a constant compares by, the way `i31.get_s` reads it.
///
/// A string is a reference, and a string pattern is compared by its bytes before the MIR is
/// built; a switch never holds one.
fn constant_payload(constant: &Const, span: Span) -> Result<i32, Trap> {
    match constant {
        Const::Int(value) => Ok(*value),
        Const::Bool(value) => Ok(i32::from(*value)),
        Const::Unit => Ok(0),
        Const::Str(_) => {
            Err(Trap::Unsupported {
                what: "a string constant in a switch",
                span,
            })
        },
    }
}

/// Reads a word as the text it has to be.
fn string(value: &Value, span: Span) -> Result<&str, Trap> {
    match value {
        Value::String(text) => Ok(text),
        _ => {
            Err(Trap::Unsupported {
                what: "a value that is not a string where a string belongs",
                span,
            })
        },
    }
}

/// The spelling of a string: quoted, with the escapes the language writes ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);

    quoted.push('"');

    for character in text.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            '\0' => quoted.push_str("\\0"),
            character => quoted.push(character),
        }
    }

    quoted.push('"');

    quoted
}

/// Reads a word as the payload of the immediate it has to be.
fn immediate(value: &Value, span: Span) -> Result<i32, Trap> {
    value.immediate().ok_or(Trap::Unsupported {
        what: "a reference where an immediate belongs",
        span,
    })
}

/// The payload an `i31` holds: the low 31 bits, sign-extended.
///
/// The interpreter computes the way the back end does: in `i32`, narrowed to the range of the
/// immediate by the same truncation `ref.i31` performs ([ADR-0018][adr-0018]).
///
/// [adr-0018]: ../../docs/adr/0018-values-as-words.md
fn wrap(value: i32) -> i32 {
    (value << 1) >> 1
}
