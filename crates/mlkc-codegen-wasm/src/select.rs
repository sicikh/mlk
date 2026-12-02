//! Selection: what every MIR value is, written as the instructions of the target ([ADR-0022]).
//!
//! Selection is mechanical. The refinements ([ADR-0020]) say what every value is known to be;
//! a value of an immediate kind is closed by `ref.i31`, an instruction that reads a number
//! opens it with `i31.get_s`, and a value that is only a word is cast where something narrower
//! reads it. Selection decides nothing else: it does not inline, it does not keep a value
//! virtual, and it does not skip a box. What it writes is what the types say, and the passes
//! that follow make it small.
//!
//! A copy of a value --- a statement of the SSA form that only reads another value --- is not an
//! instruction of the target, so it is not selected: what the copy defines is what it read.
//! What a block no path from the entry reaches holds is not selected either: its code can never
//! run, and its values are not definitions of the body.
//!
//! [adr-0020]: ../../docs/adr/0020-wasm-backend.md
//! [adr-0022]: ../../docs/adr/0022-wasm-lir.md

use mlkc_hir_def::{AdtRef, ClassLoc, EntityLoc};
use mlkc_hir_ty::{BuiltinFunction, Ty as CheckedTy};
use mlkc_lir_wasm::{
    Block, BlockId, BlockTarget as LirTarget, BodyBuilder, Inst, Op, RefTy, Terminator, Ty,
    ValueData, ValueId,
};
use mlkc_mir::{
    BlockId as MirBlockId, BlockTarget, Callee, CodeRef, Const, FunctionLoc, LambdaId, LiftedId,
    Operand, Place, PrimOp, Rvalue, Stmt, StmtKind, Terminator as MirTerminator,
    ValueId as MirValueId,
};
use mlkc_span::Span;

use crate::{
    emit::FunctionCtx,
    module::DataShape,
    refine::{self, AbiType, Refinements},
};

/// The string operation a primitive is, if it is one ([ADR-0018]).
///
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
fn string_function(op: PrimOp) -> Option<BuiltinFunction> {
    match op {
        PrimOp::StringEq => Some(BuiltinFunction::StringEq),
        PrimOp::StringAppend => Some(BuiltinFunction::StringAppend),
        PrimOp::IntToString => Some(BuiltinFunction::IntToString),
        PrimOp::StringQuoted => Some(BuiltinFunction::StringQuoted),
        _ => None,
    }
}

/// The representation a value of this kind has in the target.
pub(crate) fn ty_of(abi: AbiType) -> Ty {
    match abi {
        AbiType::Immediate => Ty::I31,
        AbiType::Word => Ty::EQREF,
    }
}

/// Lowers one SSA body into the LIR of the back end, with no pass run over it.
///
/// # Panics
///
/// Panics when `mir` is not a well-formed SSA body, which is the contract every stage before
/// selection promises ([ADR-0019][adr-0019]): a body that is not one is a compiler bug. The
/// lambdas of the body were checked with it ([ADR-0026][adr-0026]).
///
/// [adr-0019]: ../../docs/adr/0019-mir.md
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
pub(crate) fn run(code: CodeRef<'_>, ctx: &FunctionCtx<'_>) -> mlkc_lir_wasm::Body {
    Selector::new(code, ctx).select()
}

/// The one selection of one piece of code.
struct Selector<'a> {
    code: CodeRef<'a>,
    ctx: &'a FunctionCtx<'a>,
    /// What every value of the body is known to be.
    refinements: Refinements,
    /// What the result of the function crosses the ABI as.
    ret: AbiType,
    /// The LIR block of every MIR block, by the MIR block's place in its arena.
    blocks: Vec<Option<BlockId>>,
    /// The LIR value of every MIR value that was selected, by the MIR value's place in its
    /// arena.
    values: Vec<Option<ValueId>>,
    builder: BodyBuilder,
    /// The block being filled.
    current: BlockId,
    /// The instructions of the block being filled.
    insts: Vec<Inst>,
    /// The closure parameter of a lambda body, before it is cast to its environment.
    env_param: Option<ValueId>,
    /// The environment of a lambda body: its closure, as the environment type of the lambda.
    env: Option<ValueId>,
}

impl<'a> Selector<'a> {
    fn new(code: CodeRef<'a>, ctx: &'a FunctionCtx<'a>) -> Self {
        let builtins = ctx.layout.builtins();
        let refinements = Refinements::of(code, builtins, ctx.layout);
        let shape = ctx.signature.shape(builtins);

        // A parameter is the local the ABI already declares for it, so the type selection gives
        // it and the type its signature declares have to be the same one: a disagreement is a
        // gap of the check, and not something selection repairs with a cast.
        debug_assert_eq!(
            code.params
                .iter()
                .map(|value| refinements.get(*value).abi())
                .collect::<Vec<_>>(),
            shape.params,
            "every parameter to be the shape its signature declares",
        );

        let mut builder = BodyBuilder::new(ty_of(shape.ret));

        // A lifted lambda is entered with its closure, the environment first: the parameter is
        // the value the `Capture`s read through ([ADR-0026][adr-0026]).
        //
        // [adr-0026]: ../../docs/adr/0026-closure-representation.md
        let env_param = ctx.lambda.map(|lambda| {
            builder.param(ValueData {
                span: Span::dummy(),
                ty: Ty::Ref(RefTy::Type(lambda.types.closure)),
            })
        });
        let mut values: Vec<Option<ValueId>> = vec![None; code.values.len()];

        for param in code.params {
            let ty = ty_of(refinements.get(*param).abi());
            let value = builder.param(ValueData {
                span: code.values[*param].span,
                ty,
            });

            values[param.index()] = Some(value);
        }

        // A block no path from the entry reaches is emitted as nothing: the code in it can
        // never run, and a value it defines is not a definition of the body.
        let order = mlkc_mir::cfg::Cfg::of(code).reverse_postorder().to_vec();
        let mut reachable = vec![false; code.blocks.len()];

        for at in &order {
            reachable[*at] = true;
        }

        let mut blocks: Vec<Option<BlockId>> = vec![None; code.blocks.len()];

        for (at, block) in code.blocks.iter() {
            let params = if reachable[at.index()] {
                block
                    .params
                    .iter()
                    .map(|param| {
                        let ty = ty_of(refinements.get(*param).abi());
                        let value = builder.value(ValueData {
                            span: code.values[*param].span,
                            ty,
                        });

                        values[param.index()] = Some(value);

                        value
                    })
                    .collect()
            } else {
                Vec::new()
            };

            blocks[at.index()] = Some(builder.block(Block {
                params,
                insts: Vec::new(),
                term: Terminator::Unreachable {
                    span: Span::dummy(),
                },
            }));
        }

        let entry = blocks[code.entry.index()].expect("the entry to be a block of the body");

        Self {
            code,
            ctx,
            refinements,
            ret: shape.ret,
            blocks,
            values,
            builder,
            current: entry,
            insts: Vec::new(),
            env_param,
            env: None,
        }
    }

    /// Selects every block a path from the entry reaches, in reverse postorder, and finishes
    /// the body.
    fn select(mut self) -> mlkc_lir_wasm::Body {
        let ids: Vec<MirBlockId> = self.code.blocks.iter().map(|(id, _)| id).collect();
        let order = mlkc_mir::cfg::Cfg::of(self.code)
            .reverse_postorder()
            .to_vec();

        for at in order {
            self.current = self.blocks[at].expect("every block to be allocated");
            self.insts = Vec::new();

            // The environment of a lambda is read once, where the body begins: every capture is
            // a field of it ([ADR-0026][adr-0026]).
            //
            // [adr-0026]: ../../docs/adr/0026-closure-representation.md
            if at == self.code.entry.index()
                && let (Some(param), Some(lambda)) = (self.env_param, self.ctx.lambda)
                && let Some(env_type) = lambda.env
            {
                self.env = Some(self.inst(
                    Op::RefCast(RefTy::Type(env_type), param),
                    Ty::Ref(RefTy::Type(env_type)),
                    Span::dummy(),
                ));
            }

            let block = &self.code.blocks[ids[at]];

            for stmt in &block.stmts {
                self.stmt(stmt);
            }

            let term = self.terminator(&block.term);
            let insts = std::mem::take(&mut self.insts);
            let built = self.builder.block_mut(self.current);

            built.insts = insts;
            built.term = term;
        }

        let entry = self.blocks[self.code.entry.index()].expect("the entry to be a block");

        self.builder.finish(entry)
    }

    /// Selects one statement: what it computes, as the value it defines.
    fn stmt(&mut self, stmt: &'a Stmt) {
        let StmtKind::Assign { place, rvalue } = &stmt.kind;
        let Place::Value(place) = place else {
            panic!("the input of selection is an SSA body, and this one writes a slot");
        };
        let abi = self.refinements.get(*place).abi();

        // A copy of a value is not an instruction of the target: what the copy defines is what
        // it read.
        let selected = match rvalue {
            Rvalue::Use(Operand::Value(value)) => self.mapped(*value),
            Rvalue::Use(operand) => self.operand_value(operand, stmt.span),
            Rvalue::Const(constant) => self.constant(constant, stmt.span),
            Rvalue::Prim { op, args } => {
                if let Some(function) = string_function(*op) {
                    self.string_prim(function, args, stmt.span)
                } else {
                    self.prim(*op, args, stmt.span)
                }
            },
            Rvalue::Call { callee, args } => self.call(callee, args, stmt.span),
            Rvalue::Closure { lambda, captures } => self.closure(*lambda, captures, stmt.span),
            Rvalue::Capture { index } => self.capture(*index, abi, stmt.span),
            Rvalue::Data {
                data,
                constructor,
                fields,
            } => self.data_new(data, *constructor, fields, stmt.span),
            Rvalue::Field {
                data,
                constructor,
                field,
                value,
            } => self.field_value(data, *constructor, *field, value, stmt.span),
            Rvalue::IsConstructor {
                data,
                constructor,
                value,
            } => self.is_constructor(data, *constructor, value, stmt.span),
            Rvalue::Dictionary { class, fields } => self.dictionary_new(class, fields, stmt.span),
            Rvalue::DictionaryField {
                class,
                dictionary,
                index,
            } => self.dictionary_field(class, dictionary, *index, abi, stmt.span),
            Rvalue::Function { function } => self.function_value(function, stmt.span),
        };
        let selected = self.coerce(selected, abi, stmt.span);

        debug_assert!(
            self.builder
                .value_data(selected)
                .ty
                .is_subtype_of(ty_of(abi)),
            "what a statement defines to be the kind the refinements gave it",
        );

        self.values[place.index()] = Some(selected);
    }

    /// The value a statement computes, as the kind the refinement says the place is.
    ///
    /// A call through a generalized closure gives back a word while the checker recorded an
    /// immediate, and a closure is a concrete reference where the refinement is only a word:
    /// the value is narrowed or widened where it is defined, once ([ADR-0020][adr-0020]).
    ///
    /// [adr-0020]: ../../docs/adr/0020-wasm-backend.md
    fn coerce(&mut self, value: ValueId, abi: AbiType, span: Span) -> ValueId {
        match abi {
            // Anything a value is crosses as a word: an immediate and a concrete reference are
            // both `eq` references, and need no instruction.
            AbiType::Word => value,
            AbiType::Immediate => self.immediate(value, span),
        }
    }

    /// Selects a closure: the code, and the words it captures ([ADR-0026][adr-0026]).
    ///
    /// [adr-0026]: ../../docs/adr/0026-closure-representation.md
    fn closure(&mut self, lambda: LambdaId, captures: &'a [Operand], span: Span) -> ValueId {
        let layout = self.ctx.layout;
        let function = FunctionLoc::Lifted {
            origin: self.ctx.function.origin().clone(),
            id: LiftedId::Lambda(lambda),
        };
        let plan = layout
            .closure(&function)
            .unwrap_or_else(|| panic!("a closure of a lambda the module did not number"));
        let code = self.inst(
            Op::RefFunc {
                function: plan.index,
            },
            Ty::Ref(RefTy::Type(plan.types.fn_type)),
            span,
        );
        let mut fields = Vec::with_capacity(1 + captures.len());

        fields.push(code);

        for (capture, abi) in captures.iter().zip(&plan.captures) {
            fields.push(self.operand_into(capture, *abi, span));
        }

        match plan.env {
            Some(env) => {
                self.inst(
                    Op::StructNew { ty: env, fields },
                    Ty::Ref(RefTy::Type(env)),
                    span,
                )
            },
            None => {
                self.inst(
                    Op::StructNew {
                        ty: plan.types.closure,
                        fields,
                    },
                    Ty::Ref(RefTy::Type(plan.types.closure)),
                    span,
                )
            },
        }
    }

    /// Selects the construction of a data value ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn data_new(
        &mut self,
        data: &AdtRef,
        constructor: u32,
        fields: &[Operand],
        span: Span,
    ) -> ValueId {
        let key = crate::module::DataKey::of(data, self.ctx.function.origin());
        let plan = self
            .ctx
            .layout
            .data(&key)
            .cloned()
            .unwrap_or_else(|| panic!("a data type the module's code uses to be planned"));
        let value = &plan.constructors()[constructor as usize];

        match plan.shape() {
            DataShape::Empty => panic!("a value of a data type with no constructors"),
            DataShape::Erased => {
                let [field] = fields else {
                    panic!("an erased data value to be built from one field");
                };

                self.operand_into(field, value.fields()[0], span)
            },
            DataShape::Singleton => self.boxed(0, span),
            DataShape::Struct { ty } => {
                let stored = fields
                    .iter()
                    .zip(value.fields())
                    .map(|(field, abi)| self.operand_into(field, *abi, span))
                    .collect();

                self.inst(
                    Op::StructNew {
                        ty: *ty,
                        fields: stored,
                    },
                    Ty::Ref(RefTy::Type(*ty)),
                    span,
                )
            },
            DataShape::Tagged { .. } => {
                let ty = value
                    .ty()
                    .unwrap_or_else(|| panic!("a tagged constructor to have a type"));
                let mut stored = Vec::with_capacity(1 + fields.len());

                // The tag is an immediate like every other small number: the record holds a
                // reference, which is what the field of a struct is.
                stored.push(self.boxed(value.tag() as i32, span));

                for (field, abi) in fields.iter().zip(value.fields()) {
                    stored.push(self.operand_into(field, *abi, span));
                }

                self.inst(
                    Op::StructNew { ty, fields: stored },
                    Ty::Ref(RefTy::Type(ty)),
                    span,
                )
            },
        }
    }

    /// Selects the projection of one field of a data value ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn field_value(
        &mut self,
        data: &AdtRef,
        constructor: Option<u32>,
        field: u32,
        value: &Operand,
        span: Span,
    ) -> ValueId {
        let key = crate::module::DataKey::of(data, self.ctx.function.origin());
        let plan = self
            .ctx
            .layout
            .data(&key)
            .cloned()
            .unwrap_or_else(|| panic!("a data type the module's code uses to be planned"));

        match plan.shape() {
            DataShape::Empty | DataShape::Singleton => {
                panic!("a field of a data type that has no fields")
            },
            // The one field of an erased type is the value itself.
            DataShape::Erased => self.operand_word(value, span),
            DataShape::Struct { ty } => {
                let value = self.data_ref(value, *ty, span);
                let abi = plan.constructors()[0].fields()[field as usize];

                self.inst(
                    Op::StructGet {
                        ty: *ty,
                        field,
                        value,
                    },
                    ty_of(abi),
                    span,
                )
            },
            DataShape::Tagged { base } => {
                match constructor {
                    // A header field stands at the same place in every representation, and the
                    // base type is what carries it.
                    None => {
                        let value = self.data_ref(value, *base, span);
                        let abi = plan.header()[field as usize];

                        self.inst(
                            Op::StructGet {
                                ty: *base,
                                field: field + 1,
                                value,
                            },
                            ty_of(abi),
                            span,
                        )
                    },
                    Some(constructor) => {
                        let value_of = &plan.constructors()[constructor as usize];
                        let ty = value_of
                            .ty()
                            .unwrap_or_else(|| panic!("a tagged constructor to have a type"));
                        let value = self.data_ref(value, ty, span);
                        let abi = value_of.fields()[field as usize];

                        self.inst(
                            Op::StructGet {
                                ty,
                                field: field + 1,
                                value,
                            },
                            ty_of(abi),
                            span,
                        )
                    },
                }
            },
        }
    }

    /// Selects the test of a constructor's tag ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn is_constructor(
        &mut self,
        data: &AdtRef,
        constructor: u32,
        value: &Operand,
        span: Span,
    ) -> ValueId {
        let key = crate::module::DataKey::of(data, self.ctx.function.origin());
        let plan = self
            .ctx
            .layout
            .data(&key)
            .cloned()
            .unwrap_or_else(|| panic!("a data type the module's code uses to be planned"));

        match plan.shape() {
            DataShape::Empty => panic!("a test of a data type with no constructors"),
            DataShape::Erased | DataShape::Singleton | DataShape::Struct { .. } => {
                self.inst(Op::I32Const(1), Ty::I32, span)
            },
            DataShape::Tagged { base } => {
                let value = self.data_ref(value, *base, span);
                let tag = self.inst(
                    Op::StructGet {
                        ty: *base,
                        field: 0,
                        value,
                    },
                    Ty::I31,
                    span,
                );
                let tag = self.inst(Op::I31GetS(tag), Ty::I32, span);
                let wanted = self.inst(
                    Op::I32Const(plan.constructors()[constructor as usize].tag() as i32),
                    Ty::I32,
                    span,
                );

                self.inst(Op::I32Eq(tag, wanted), Ty::I32, span)
            },
        }
    }

    /// Selects the construction of a dictionary: the fields in the order the class declares them
    /// ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn dictionary_new(
        &mut self,
        class: &EntityLoc<ClassLoc>,
        fields: &[Operand],
        span: Span,
    ) -> ValueId {
        let ty = self.ctx.layout.dict(class).map_or_else(
            || panic!("a dictionary of a class the module did not plan"),
            |plan| plan.ty(),
        );
        let elements = fields
            .iter()
            .map(|field| self.operand_word(field, span))
            .collect();

        self.inst(
            Op::ArrayNew { ty, elements },
            Ty::Ref(RefTy::Type(ty)),
            span,
        )
    }

    /// Selects one field of a dictionary ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn dictionary_field(
        &mut self,
        class: &EntityLoc<ClassLoc>,
        dictionary: &Operand,
        index: u32,
        abi: AbiType,
        span: Span,
    ) -> ValueId {
        let (ty, dictionary) = self.dictionary_value(class, dictionary, span);

        self.inst(
            Op::ArrayGet {
                ty,
                value: dictionary,
                index,
            },
            ty_of(abi),
            span,
        )
    }

    /// A dictionary as a reference to the array type of its class ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn dictionary_value(
        &mut self,
        class: &EntityLoc<ClassLoc>,
        dictionary: &Operand,
        span: Span,
    ) -> (u32, ValueId) {
        let ty = self.ctx.layout.dict(class).map_or_else(
            || panic!("a dictionary of a class the module did not plan"),
            |plan| plan.ty(),
        );
        let dictionary = self.operand_word(dictionary, span);
        let dictionary = match self.builder.value_data(dictionary).ty {
            Ty::Ref(RefTy::Type(found)) if found == ty => dictionary,
            _ => {
                self.inst(
                    Op::RefCast(RefTy::Type(ty), dictionary),
                    Ty::Ref(RefTy::Type(ty)),
                    span,
                )
            },
        };

        (ty, dictionary)
    }

    /// Selects a function of the module as a value: a closure with no captures, which is what
    /// a dictionary field holds ([ADR-0026], [ADR-0040]).
    ///
    /// [ADR-0026]: ../../docs/adr/0026-closure-representation.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn function_value(&mut self, function: &FunctionLoc, span: Span) -> ValueId {
        let plan = self
            .ctx
            .layout
            .closure(function)
            .unwrap_or_else(|| panic!("a function value of a function that is not a closure"));
        let (index, fn_type, closure) = (plan.index, plan.types.fn_type, plan.types.closure);

        debug_assert!(plan.env.is_none(), "a function value to capture nothing",);

        let code = self.inst(
            Op::RefFunc { function: index },
            Ty::Ref(RefTy::Type(fn_type)),
            span,
        );

        self.inst(
            Op::StructNew {
                ty: closure,
                fields: vec![code],
            },
            Ty::Ref(RefTy::Type(closure)),
            span,
        )
    }

    /// A data value as a reference to one of its concrete types, casting a word where nothing
    /// more is known.
    fn data_ref(&mut self, operand: &Operand, ty: u32, span: Span) -> ValueId {
        let value = self.operand_word(operand, span);

        if let Ty::Ref(RefTy::Type(index)) = self.builder.value_data(value).ty
            && self.ctx.layout.data_upcasts(index, ty)
        {
            return value;
        }

        self.inst(
            Op::RefCast(RefTy::Type(ty), value),
            Ty::Ref(RefTy::Type(ty)),
            span,
        )
    }

    /// Selects a capture: one field of the environment the lambda was entered with.
    fn capture(&mut self, index: u32, abi: AbiType, span: Span) -> ValueId {
        let Some(lambda) = self.ctx.lambda else {
            panic!("a capture outside a lambda body");
        };
        let Some(env_type) = lambda.env else {
            panic!("a capture of a lambda that captured nothing");
        };
        let env = self
            .env
            .expect("the environment of a capturing lambda to be read");

        self.inst(
            Op::StructGet {
                ty: env_type,
                field: index + 1,
                value: env,
            },
            ty_of(abi),
            span,
        )
    }

    /// The LIR value a MIR value was selected to.
    fn mapped(&self, value: MirValueId) -> ValueId {
        self.values[value.index()].unwrap_or_else(|| {
            panic!(
                "{} of the MIR is not selected by the time it is read",
                mlkc_mir::dump::value_label(value),
            )
        })
    }

    /// Selects an operand as the value it is.
    fn operand_value(&mut self, operand: &Operand, span: Span) -> ValueId {
        match operand {
            Operand::Value(value) => self.mapped(*value),
            Operand::Const(constant) => self.constant(constant, span),
            Operand::Local(_) => {
                panic!("the input of selection is an SSA body, and this one reads a slot")
            },
        }
    }

    /// Selects a constant as the word it is.
    fn constant(&mut self, constant: &Const, span: Span) -> ValueId {
        match constant {
            Const::Int(value) => self.boxed(*value, span),
            Const::Bool(value) => self.boxed(i32::from(*value), span),
            Const::Unit => self.boxed(0, span),
            Const::Str(value) => self.inst(Op::String(value.clone()), Ty::EQREF, span),
        }
    }

    /// Selects a number, boxed.
    fn boxed(&mut self, number: i32, span: Span) -> ValueId {
        let number = self.inst(Op::I32Const(number), Ty::I32, span);

        self.inst(Op::RefI31(number), Ty::I31, span)
    }

    /// Selects an operand as the number inside it.
    fn operand_i32(&mut self, operand: &Operand, span: Span) -> ValueId {
        match operand {
            Operand::Value(value) => {
                let value = self.mapped(*value);

                self.number(value, span)
            },
            Operand::Const(constant) => {
                match constant {
                    Const::Int(value) => self.inst(Op::I32Const(*value), Ty::I32, span),
                    Const::Bool(value) => self.inst(Op::I32Const(i32::from(*value)), Ty::I32, span),
                    Const::Unit => self.inst(Op::I32Const(0), Ty::I32, span),
                    Const::Str(_) => panic!("a string is read as a number"),
                }
            },
            Operand::Local(_) => {
                panic!("the input of selection is an SSA body, and this one reads a slot")
            },
        }
    }

    /// Selects an operand as the word it is, without opening it.
    fn operand_word(&mut self, operand: &Operand, span: Span) -> ValueId {
        match operand {
            Operand::Value(value) => self.mapped(*value),
            Operand::Const(constant) => self.constant(constant, span),
            Operand::Local(_) => {
                panic!("the input of selection is an SSA body, and this one reads a slot")
            },
        }
    }

    /// Selects an operand as the representation a shape crosses the ABI as.
    fn operand_into(&mut self, operand: &Operand, abi: AbiType, span: Span) -> ValueId {
        match abi {
            AbiType::Immediate => {
                let value = self.operand_value(operand, span);

                self.immediate(value, span)
            },
            AbiType::Word => self.operand_word(operand, span),
        }
    }

    /// The number inside a value, opening it where it is a word.
    fn number(&mut self, value: ValueId, span: Span) -> ValueId {
        match self.builder.value_data(value).ty {
            Ty::I32 => value,
            Ty::I31 => self.inst(Op::I31GetS(value), Ty::I32, span),
            Ty::Ref(_) => {
                let cast = self.inst(Op::RefCast(RefTy::I31, value), Ty::I31, span);

                self.inst(Op::I31GetS(cast), Ty::I32, span)
            },
        }
    }

    /// A value as an immediate, narrowing it where it is only a word.
    fn immediate(&mut self, value: ValueId, span: Span) -> ValueId {
        match self.builder.value_data(value).ty {
            Ty::I31 => value,
            Ty::Ref(_) => self.inst(Op::RefCast(RefTy::I31, value), Ty::I31, span),
            Ty::I32 => self.inst(Op::RefI31(value), Ty::I31, span),
        }
    }

    /// Selects one of the string operations of the compiler: a call of the helper the module
    /// declares ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    fn string_prim(
        &mut self,
        function: BuiltinFunction,
        args: &'a [Operand],
        span: Span,
    ) -> ValueId {
        let plan = self
            .ctx
            .layout
            .string_helper(function)
            .unwrap_or_else(|| panic!("a string operation the layout did not plan"));
        let mut arguments = Vec::with_capacity(args.len());

        for arg in args {
            let value = self.operand_value(arg, span);

            arguments.push(match function {
                // The text is a word, and the integer is the immediate inside its box.
                BuiltinFunction::IntToString => self.immediate(value, span),
                BuiltinFunction::StringEq
                | BuiltinFunction::StringAppend
                | BuiltinFunction::StringQuoted => self.operand_word(arg, span),
            });
        }

        self.inst(
            Op::Call {
                function: plan.function(),
                args: arguments,
            },
            match function {
                // An equality gives back the boxed boolean, which is a word.
                BuiltinFunction::StringEq => Ty::I31,
                BuiltinFunction::StringAppend
                | BuiltinFunction::IntToString
                | BuiltinFunction::StringQuoted => Ty::EQREF,
            },
            span,
        )
    }

    /// Selects a primitive, boxed into the word it computes.
    fn prim(&mut self, op: PrimOp, args: &'a [Operand], span: Span) -> ValueId {
        use PrimOp::{
            BoolAnd, BoolEq, BoolNe, BoolNot, BoolOr, IntAdd, IntDiv, IntEq, IntGe, IntGt, IntLe,
            IntLt, IntMul, IntNe, IntNeg, IntSub, RefEq,
        };

        let number = match op {
            IntAdd => self.binary(args, span, Op::I32Add),
            IntSub => self.binary(args, span, Op::I32Sub),
            IntMul => self.binary(args, span, Op::I32Mul),
            IntDiv => self.binary(args, span, Op::I32DivS),
            IntEq | BoolEq => self.binary(args, span, Op::I32Eq),
            IntNe | BoolNe => self.binary(args, span, Op::I32Ne),
            IntLt => self.binary(args, span, Op::I32LtS),
            IntLe => self.binary(args, span, Op::I32LeS),
            IntGt => self.binary(args, span, Op::I32GtS),
            IntGe => self.binary(args, span, Op::I32GeS),
            BoolAnd => self.binary(args, span, Op::I32And),
            BoolOr => self.binary(args, span, Op::I32Or),
            IntNeg => {
                let [operand] = args else {
                    panic!("a unary primitive to take one operand");
                };
                let zero = self.inst(Op::I32Const(0), Ty::I32, span);
                let operand = self.operand_i32(operand, span);

                self.inst(Op::I32Sub(zero, operand), Ty::I32, span)
            },
            BoolNot => {
                let [operand] = args else {
                    panic!("a unary primitive to take one operand");
                };
                let operand = self.operand_i32(operand, span);

                self.inst(Op::I32Eqz(operand), Ty::I32, span)
            },
            RefEq => {
                let [lhs, rhs] = args else {
                    panic!("a binary primitive to take two operands");
                };
                let lhs = self.operand_word(lhs, span);
                let rhs = self.operand_word(rhs, span);

                self.inst(Op::RefEq(lhs, rhs), Ty::I32, span)
            },
            PrimOp::StringEq
            | PrimOp::StringAppend
            | PrimOp::IntToString
            | PrimOp::StringQuoted => {
                unreachable!("a string operation is selected as a call of its helper")
            },
        };

        self.inst(Op::RefI31(number), Ty::I31, span)
    }

    /// Selects a binary instruction over two numbers.
    fn binary(
        &mut self,
        args: &'a [Operand],
        span: Span,
        op: fn(ValueId, ValueId) -> Op,
    ) -> ValueId {
        let [lhs, rhs] = args else {
            panic!("a binary primitive to take two operands");
        };
        let lhs = self.operand_i32(lhs, span);
        let rhs = self.operand_i32(rhs, span);

        self.inst(op(lhs, rhs), Ty::I32, span)
    }

    /// Selects a call, whose result is the shape its callee declares.
    fn call(&mut self, callee: &Callee, args: &'a [Operand], span: Span) -> ValueId {
        match callee {
            Callee::Direct(function) => {
                let index = self.ctx.layout.function_index(function).unwrap_or_else(|| {
                    panic!("a call to a function the module neither declares nor imports")
                });
                let signature = self
                    .ctx
                    .layout
                    .signature_of(function)
                    .expect("a function with an index to have a signature");
                let shape = signature.shape(self.ctx.layout.builtins());
                let mut arguments = Vec::with_capacity(args.len());

                assert_eq!(
                    args.len(),
                    shape.params.len(),
                    "a call to pass one argument per parameter of its callee",
                );

                // An argument crosses as the shape of the callee says; an immediate crossing
                // into a word needs nothing, because an immediate is an `eq` reference.
                for (argument, abi) in args.iter().zip(&shape.params) {
                    arguments.push(self.operand_into(argument, *abi, span));
                }

                self.inst(
                    Op::Call {
                        function: index,
                        args: arguments,
                    },
                    ty_of(shape.ret),
                    span,
                )
            },
            Callee::Dictionary {
                class,
                dictionary,
                index,
                ty,
            } => {
                // A method of a dictionary is a function of the dictionary first
                // ([ADR-0040]): the field is read from the record, cast to the shape every
                // dictionary of the class holds, and called with the dictionary as the first
                // argument the lowering passed.
                //
                // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
                let layout = self.ctx.layout;
                let builtins = layout.builtins();
                let CheckedTy::Fn { params, ret } = ty else {
                    panic!("a dictionary method whose type is not a function type")
                };
                let shape = crate::module::FnShape {
                    params: params
                        .iter()
                        .map(|param| refine::of_ty(param, builtins).abi())
                        .collect(),
                    ret: refine::of_ty(ret, builtins).abi(),
                };
                let types = layout.closure_types(&shape).unwrap_or_else(|| {
                    panic!("the shape of a dictionary method to be in the type plan")
                });
                let (array, dictionary) = self.dictionary_value(class, dictionary, span);
                let field = self.inst(
                    Op::ArrayGet {
                        ty: array,
                        value: dictionary,
                        index: *index,
                    },
                    Ty::EQREF,
                    span,
                );
                let closure = self.closure_word(field, types.closure, span);

                assert_eq!(
                    args.len(),
                    shape.params.len(),
                    "a call to pass one argument per parameter of its callee, the dictionary first",
                );

                let mut arguments = Vec::with_capacity(args.len() + 1);

                // The environment of the code is the closure itself, and the dictionary is the
                // first parameter the code reads.
                arguments.push(closure);

                for (argument, abi) in args.iter().zip(&shape.params) {
                    arguments.push(self.operand_into(argument, *abi, span));
                }

                let code = self.inst(
                    Op::StructGet {
                        ty: types.closure,
                        field: 0,
                        value: closure,
                    },
                    Ty::Ref(RefTy::Type(types.fn_type)),
                    span,
                );

                self.inst(
                    Op::CallRef {
                        signature: types.fn_type,
                        callee: code,
                        args: arguments,
                    },
                    ty_of(shape.ret),
                    span,
                )
            },
            Callee::Indirect(callee) => {
                // The shape of the call is the shape of the callee's checked type: a closure a
                // `let` generalized is called as the word shape its code was compiled over, and
                // the result is narrowed at the use ([ADR-0026][adr-0026]).
                //
                // [adr-0026]: ../../docs/adr/0026-closure-representation.md
                let shape = refine::closure_shape_of_ty(
                    self.operand_ty(callee),
                    self.ctx.layout.builtins(),
                )
                .unwrap_or_else(|| {
                    panic!("a call through a value whose checked type is not a function type")
                });
                let types = self
                    .ctx
                    .layout
                    .closure_types(&shape)
                    .unwrap_or_else(|| panic!("the shape of a call to be in the type plan"));

                assert_eq!(
                    args.len(),
                    shape.params.len(),
                    "a call to pass one argument per parameter of its callee",
                );

                let closure = self.closure_value(callee, types.closure, span);
                let mut arguments = Vec::with_capacity(args.len() + 1);

                // The environment of the lifted function is the closure itself.
                arguments.push(closure);

                for (argument, abi) in args.iter().zip(&shape.params) {
                    arguments.push(self.operand_into(argument, *abi, span));
                }

                let code = self.inst(
                    Op::StructGet {
                        ty: types.closure,
                        field: 0,
                        value: closure,
                    },
                    Ty::Ref(RefTy::Type(types.fn_type)),
                    span,
                );

                self.inst(
                    Op::CallRef {
                        signature: types.fn_type,
                        callee: code,
                        args: arguments,
                    },
                    ty_of(shape.ret),
                    span,
                )
            },
        }
    }

    /// Selects a closure as the value its code is read from.
    ///
    /// A value that is already a reference of the type --- the closure type or an environment
    /// of it --- is read as it is; anything else, a word and nothing more, is cast, exactly as
    /// a structure is cast where a field is read.
    fn closure_value(&mut self, operand: &Operand, closure: u32, span: Span) -> ValueId {
        let value = self.operand_word(operand, span);

        self.closure_word(value, closure, span)
    }

    /// A value as the closure it is, casting a word where nothing more is known.
    fn closure_word(&mut self, value: ValueId, closure: u32, span: Span) -> ValueId {
        if let Ty::Ref(RefTy::Type(index)) = self.builder.value_data(value).ty
            && self.ctx.layout.upcasts(index, closure)
        {
            return value;
        }

        self.inst(
            Op::RefCast(RefTy::Type(closure), value),
            Ty::Ref(RefTy::Type(closure)),
            span,
        )
    }

    /// The checked type of the value an operand reads.
    fn operand_ty(&self, operand: &Operand) -> &CheckedTy {
        match operand {
            Operand::Value(value) => &self.code.values[*value].ty,
            Operand::Const(_) => panic!("a callee that is a constant"),
            Operand::Local(_) => {
                panic!("the input of selection is an SSA body, and this one reads a slot")
            },
        }
    }

    /// Selects a terminator.
    fn terminator(&mut self, term: &'a MirTerminator) -> Terminator {
        match term {
            MirTerminator::Goto { target, span } => {
                Terminator::Goto {
                    target: self.edge(target, *span),
                    span: *span,
                }
            },
            MirTerminator::Branch {
                cond,
                then_,
                else_,
                span,
            } => {
                let cond = self.operand_i32(cond, *span);
                let then_ = self.edge(then_, *span);
                let else_ = self.edge(else_, *span);

                Terminator::Branch {
                    cond,
                    then_,
                    else_,
                    span: *span,
                }
            },
            MirTerminator::Switch {
                scrutinee,
                arms,
                otherwise,
                span,
            } => {
                let scrutinee = self.operand_i32(scrutinee, *span);
                let mut selected = Vec::with_capacity(arms.len());

                for (constant, target) in arms {
                    let value = match constant {
                        Const::Int(value) => *value,
                        Const::Bool(value) => i32::from(*value),
                        Const::Unit => 0,
                        Const::Str(_) => panic!("a string read by a switch"),
                    };
                    let target = self.edge(target, *span);

                    selected.push((value, target));
                }

                let otherwise = self.edge(otherwise, *span);

                Terminator::Switch {
                    scrutinee,
                    arms: selected,
                    otherwise,
                    span: *span,
                }
            },
            MirTerminator::Return { value, span } => {
                let value = self.operand_into(value, self.ret, *span);

                Terminator::Return { value, span: *span }
            },
            MirTerminator::Unreachable { span } => Terminator::Unreachable { span: *span },
        }
    }

    /// Selects an edge: its arguments as the parameters of its target want them.
    fn edge(&mut self, target: &'a BlockTarget, span: Span) -> LirTarget {
        let destination = &self.code.blocks[target.block];

        debug_assert_eq!(
            destination.params.len(),
            target.args.len(),
            "an edge to pass one argument per parameter of its target",
        );

        let mut args = Vec::with_capacity(target.args.len());

        for (param, argument) in destination.params.iter().zip(&target.args) {
            let abi = self.refinements.get(*param).abi();

            args.push(self.operand_into(argument, abi, span));
        }

        LirTarget {
            block: self.blocks[target.block.index()].expect("every block to be allocated"),
            args,
        }
    }

    /// Appends an instruction, defining a value of `ty`.
    fn inst(&mut self, op: Op, ty: Ty, span: Span) -> ValueId {
        let value = self.builder.value(ValueData { span, ty });

        self.insts.push(Inst { value, op, span });

        value
    }
}
