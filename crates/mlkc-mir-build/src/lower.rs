//! The lowering of a checked body into the CFG form of MIR.
//!
//! The lowering is one walk of the HIR body in post-order, one slot per expression: the
//! operands of an expression are read from the slots of its children, and the result is
//! assigned to the slot of the expression ([ADR-0019][adr-0019]). What the walk reads of the
//! checker is the type of every node --- which is what picks a `PrimOp` and what a `ValueData`
//! remembers --- and what it reads of the resolution is a callee: the path of a call is
//! resolved the way the check resolved it, and never by walking a module table here.
//!
//! A body of one block is what the walk makes of an expression with no choice in it. An `if`
//! is lowered into blocks of its own: every condition is evaluated in a block that branches,
//! every arm is a block that writes the slot of the expression and goes to the block the arms
//! meet in, and what is written after the `if` is written in that block. The blocks are
//! allocated as the walk meets them, and a block is filled when control reaches its end, so
//! a terminator names blocks that are filled later.
//!
//! [adr-0019]: ../../docs/adr/0019-mir.md
//!
//! A body whose check reported a mistake is not lowered: a `Ty::Error` expression has no
//! meaning to lower, and the driver is what asks for MIR only when the body checks clean. The
//! walk is total over such a body: what it cannot lower is a mistake the check should have
//! reported, so it is an internal compiler exception and not a diagnostic ([adr-0019]).
//!
//! A lambda and a function declared in a `local` are lowered into bodies of their own, flat
//! ([ADR-0026]): the HIR keeps them inside the body that declares them, because a HIR body is
//! the unit of incrementality, and MIR lifts them so that nothing after it treats them
//! specially. Each is entered with its own parameters and its own code; a lambda is moreover
//! entered with its environment at run time, and what it captured is
//! [`Body::captures`](mlkc_mir::Body::captures).
//!
//! [ADR-0026]: ../../docs/adr/0026-closure-representation.md

use std::sync::Arc;

use mlkc_diagnostics::ice;
use mlkc_hir_def::{
    AdtLoc, AdtRef, BinaryOp, Body, BodyEntityLoc, BodyLoc, BodySourceMap, ConstructorLoc,
    EntityLoc, Expr, ExprId, ImplLoc, ItemLocLike, ItemTree, LambdaParam, Literal, LocalDefId,
    LocalImplId, LocalMemberId, MemberOwner, ModuleId, Name, Namespace, Pat, PatArg, PatId,
    PathAnchor, PathData, PatternMember, Resolution, SelectorLoc, UnaryOp, ValueMember, Walk,
};
use mlkc_hir_ty::{
    BuiltinFunction, CheckDeps, CheckedBody, ClassApplication, DataTypes, DictionaryMethod,
    Evidence, INT_MAX, INT_MIN, Ty,
};
use mlkc_la_arena::ArenaMap;
use mlkc_mir::{
    Block, BlockId, BlockTarget, Bodies, Body as MirBody, BodyBuilder, Callee, CaptureData, Const,
    FunctionLoc, LambdaId, LiftedId, LocalData, LocalId, Operand, Place, PrimOp, Rvalue, Stmt,
    StmtKind, Terminator, ValueData,
};
use mlkc_span::Span;
use rustc_hash::FxHashMap;

/// Lowers the checked body of an entity into the CFG form of MIR: the body of the entity, and
/// every function it declares, each a body of its own.
///
/// `tree` is the surface of the module the body is of: the lowering checks that the entity and
/// the body are of one module, and reads nothing else of it. `source_map` is where the nodes of
/// the HIR body are written ([`BodySourceMap`]), `checked` is what the check of the body left
/// behind, and `resolution` and `deps` are what the check read: a path of a call is resolved
/// with the same walk the check used ([`Walk::entity_of`]), so the two read it the same way
/// ([ADR-0019][adr-0019]).
///
/// The pass reports nothing: semantics is checked in the checker, and every node of a body the
/// check accepted has a meaning this walk can lower. A node it cannot lower is a gap of the
/// check, and the pass says so by stopping with an internal compiler exception --- it never
/// manufactures a body out of a construct the language does not have.
///
/// # Panics
///
/// Panics, as an internal compiler exception, if a node of the body is one the check accepted
/// and this walk cannot lower --- a gap of the check;
/// if the body declares a function in a `local` and holds no root for it;
/// or if a lambda the lowering allocated was never written.
///
/// [adr-0019]: ../../docs/adr/0019-mir.md
pub fn lower_body(
    owner: BodyEntityLoc,
    tree: &ItemTree,
    body: &Body,
    source_map: &BodySourceMap,
    checked: &CheckedBody,
    resolution: &Resolution,
    deps: &CheckDeps,
) -> Bodies {
    debug_assert_eq!(
        owner.module(),
        tree.module(),
        "a body is of an entity of the tree it is lowered against",
    );

    let module = owner.module();
    let mut walk = Walk::of(deps.graph(), deps.closure());
    let mut lambdas: Vec<Option<MirBody>> = Vec::new();

    // The body of the entity itself, first: its code is what a reader starts from, and the
    // bodies lifted out of it follow it.
    let ty = deps
        .types(module)
        .and_then(|types| types.abi_signature_of(&owner))
        .unwrap_or(Ty::Error);
    // The hidden dictionary parameters come before the written ones, and no name binds them.
    let mut names = Vec::new();

    if let Ty::Fn { params, .. } = &ty
        && let Some(hidden) = params.len().checked_sub(body.params().len())
    {
        names.resize(hidden, None);
    }

    names.extend(param_names(body, body.params()));

    let function = FunctionLoc::Entity(owner.clone());
    let mut builder = BodyBuilder::new(function, ty.clone())
        .name(owner.item.name().cloned())
        .param_names(names);
    let entry = open_block(&mut builder);
    let lowerer = Lowerer {
        origin: owner.clone(),
        module,
        body,
        source_map,
        checked,
        deps,
        resolution,
        walk: &mut walk,
        builder,
        lambdas: &mut lambdas,
        slots: ArenaMap::default(),
        pat_slots: ArenaMap::default(),
        current: entry,
        stmts: Vec::new(),
        receiver: None,
        dictionaries: Vec::new(),
        local_impl_dictionaries: FxHashMap::default(),
        is_member: matches!(owner.item, BodyLoc::Member(_)),
        member_impl: None,
    };

    let root = lowerer.run_root(entry, ty);

    // The functions declared in a `local`, in the order the arena of the HIR body holds them.
    let mut locals = Vec::new();

    for id in body.local_function_ids() {
        let data = &body[id];
        let ty = checked
            .local_type(LocalDefId::Function(id))
            .cloned()
            .unwrap_or(Ty::Error);
        let function = FunctionLoc::Lifted {
            origin: owner.clone(),
            id: LiftedId::Local(id),
        };
        let mut builder = BodyBuilder::new(function, ty)
            .name(Some(data.name.clone()))
            .param_names(param_names(body, &data.params));
        let entry = open_block(&mut builder);
        let root = body
            .local_function_root(id)
            .expect("a function declared inside a body to have a root");
        let lowerer = Lowerer {
            origin: owner.clone(),
            module,
            body,
            source_map,
            checked,
            deps,
            resolution,
            walk: &mut walk,
            builder,
            lambdas: &mut lambdas,
            slots: ArenaMap::default(),
            pat_slots: ArenaMap::default(),
            current: entry,
            stmts: Vec::new(),
            receiver: None,
            dictionaries: Vec::new(),
            local_impl_dictionaries: FxHashMap::default(),
            is_member: false,
            member_impl: None,
        };

        locals.push(lowerer.run(entry, root, &data.params));
    }

    // The methods of the impls declared in a `local`, in the order the body's arenas hold
    // them: each is a lifted function that takes the dictionary of its impl first, the way
    // the method of a module impl does ([ADR-0036], [ADR-0040]).
    //
    // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    for implementation in body.local_impl_ids() {
        let data = &body[implementation];
        let Some(local) = checked.local_impl(implementation) else {
            continue;
        };

        for member in &data.members {
            let id = LocalMemberId::new(implementation, member.index);
            let Some(checked_member) = local.member(id) else {
                continue;
            };
            let Some(root) = body.local_member_root(id) else {
                continue;
            };
            let function = FunctionLoc::Lifted {
                origin: owner.clone(),
                id: LiftedId::LocalImplMember(id),
            };
            let ty = local_member_abi(local, checked_member);
            let hidden = {
                let Ty::Fn { params, .. } = &ty else {
                    ice!("the ABI signature of a member body to be a function type")
                };

                params.len().saturating_sub(member.params.len())
            };
            let mut names = vec![None; hidden];

            names.extend(param_names(body, &member.params));

            let mut builder = BodyBuilder::new(function, ty.clone())
                .name(Some(member.name.clone()))
                .param_names(names);
            let entry = open_block(&mut builder);
            let lowerer = Lowerer {
                origin: owner.clone(),
                module,
                body,
                source_map,
                checked,
                deps,
                resolution,
                walk: &mut walk,
                builder,
                lambdas: &mut lambdas,
                slots: ArenaMap::default(),
                pat_slots: ArenaMap::default(),
                current: entry,
                stmts: Vec::new(),
                receiver: None,
                dictionaries: Vec::new(),
                local_impl_dictionaries: FxHashMap::default(),
                is_member: true,
                member_impl: Some(implementation),
            };

            locals.push(lowerer.run_member(entry, root, &member.params, ty));
        }
    }

    // The lambdas, in the order they were written; every entry was filled by the walk that
    // wrote it.
    let lifted = lambdas
        .into_iter()
        .map(|lambda| lambda.expect("every lambda the lowering allocated to be written"));
    let mut bodies = Vec::with_capacity(1 + locals.len());

    bodies.push(Arc::new(root));
    bodies.extend(locals.into_iter().map(Arc::new));
    bodies.extend(lifted.map(Arc::new));

    Bodies { bodies }
}

/// The ABI signature of a method of an impl declared in a `local` ([ADR-0036], [ADR-0040]).
///
/// The dictionary of the impl comes first, the dictionaries of the method's own constraints
/// after it, and the written parameters last, as they do for the method of a module impl.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn local_member_abi(
    implementation: &mlkc_hir_ty::CheckedLocalImpl,
    member: &mlkc_hir_ty::CheckedLocalMember,
) -> Ty {
    let Ty::Fn { params, ret } = member.ty() else {
        ice!("a class method whose type is not a function type")
    };
    let receiver = Ty::Dict {
        class: implementation.head().class().clone(),
        args: implementation.parameters().to_vec(),
    };
    let mut all = Vec::with_capacity(1 + member.constraints().len() + params.len());

    all.push(receiver);
    all.extend(member.constraints().iter().map(dictionary_type));
    all.extend(params.iter().cloned());

    Ty::function(all, ret.as_ref().clone())
}

/// The type of the dictionary of a class application ([ADR-0040]).
///
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn dictionary_type(application: &ClassApplication) -> Ty {
    Ty::Dict {
        class: application.class().clone(),
        args: application.args().to_vec(),
    }
}

/// The names of the parameters of a function, in order.
fn param_names(body: &Body, params: &[PatId]) -> Vec<Option<Name>> {
    params
        .iter()
        .map(|pat| {
            match &body[*pat] {
                Pat::Bind(name) => Some(name.clone()),
                Pat::Missing
                | Pat::Wildcard
                | Pat::Literal(_)
                | Pat::Path(_)
                | Pat::Constructor { .. } => None,
            }
        })
        .collect()
}

/// Opens a block: a placeholder the lowering fills when control reaches its end.
///
/// A block is opened before it is filled: a terminator names the blocks control goes to, and
/// a block that is not filled yet has no terminator to be named by.
fn open_block(builder: &mut BodyBuilder) -> BlockId {
    builder.block(Block {
        params: Vec::new(),
        stmts: Vec::new(),
        term: Terminator::Unreachable {
            span: Span::dummy(),
        },
    })
}

/// The lowering of one body.
struct Lowerer<'a, 'g> {
    /// The entity whose HIR body is being lowered; every function lifted out of it names it.
    origin: BodyEntityLoc,
    /// The module the body is of.
    module: ModuleId,
    /// The HIR body.
    body: &'a Body,
    /// Where the nodes of the HIR body are written.
    source_map: &'a BodySourceMap,
    /// The types the check recorded.
    checked: &'a CheckedBody,
    /// What the check read: the projects, the closure, the surfaces, and the data types of the
    /// language.
    deps: &'a CheckDeps,
    /// What the resolution of the module left: what each import resolved to.
    resolution: &'a Resolution,
    /// The walk over the closure the check was handed: what resolves the path of a call.
    walk: &'a mut Walk<'g>,
    /// The MIR body under construction.
    builder: BodyBuilder,
    /// The lambdas written while this HIR body is lowered, flat, by their place in the order
    /// they were written. A body is allocated an entry when the walk meets the expression that
    /// writes it, and the entry is filled once the lambda's own walk is over, so that a lambda
    /// written inside a lambda is an entry of the same list ([ADR-0026]).
    ///
    /// [adr-0026]: ../../docs/adr/0026-closure-representation.md
    lambdas: &'a mut Vec<Option<MirBody>>,
    /// The slot of every expression, once it is lowered.
    slots: ArenaMap<ExprId, LocalId>,
    /// The slot of every pattern, once it is bound.
    pat_slots: ArenaMap<PatId, LocalId>,
    /// The block being built: the statements collected so far are its, and filling it gives it
    /// the terminator control goes on with.
    current: BlockId,
    /// The statements of the block being built, in the order they were lowered.
    stmts: Vec<Stmt>,
    /// The slot of the dictionary of the class or impl the body is a member of, where it is one
    /// ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    receiver: Option<LocalId>,
    /// The slots of the dictionaries the constraints of the body bind, in the order the
    /// declaration writes them ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    dictionaries: Vec<LocalId>,
    /// The operand of the dictionary of every impl the body declares in a `local` block, by
    /// the impl ([ADR-0036]). A use in the `in` expression reads the value the declaration
    /// built, and the dictionary is built once.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    local_impl_dictionaries: FxHashMap<LocalImplId, Operand>,
    /// Whether the body is a member's: its first hidden parameter is the dictionary it reads
    /// its siblings through ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    is_member: bool,
    /// The impl a lifted member body belongs to, if it is one ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    member_impl: Option<LocalImplId>,
}

impl Lowerer<'_, '_> {
    /// Lowers the body of the entity itself and finishes it.
    ///
    /// The hidden dictionaries come first, in the order the ABI signature lists them: the
    /// dictionary of the class for a member, then the dictionaries of the constraints the
    /// declaration binds ([ADR-0037], [ADR-0040]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn run_root(mut self, entry: BlockId, abi: Ty) -> MirBody {
        let written = self.body.params().len();
        let Ty::Fn { params, .. } = abi else {
            ice!("the ABI signature of a body to be a function type")
        };
        let hidden = params
            .len()
            .checked_sub(written)
            .unwrap_or_else(|| ice!("the ABI signature of a body to hold its parameters"));

        for ty in &params[..hidden] {
            self.hidden_parameter(ty.clone());
        }

        for (pat, ty) in self.body.params().iter().zip(&params[hidden..]) {
            self.parameter(*pat, ty.clone());
        }

        let root = self.body.root();
        let value = self.expr(root);
        let span = self.span_expr(root);
        self.seal(Terminator::Return {
            value: Operand::Local(value),
            span,
        });

        self.builder.finish(entry)
    }

    /// Lowers the body of a method of an impl declared in a `local` and finishes it.
    ///
    /// The hidden parameters come first, as they do for the method of a module impl: the
    /// dictionary of the impl, whose field the method is, then the dictionaries of the
    /// method's own constraints ([ADR-0036], [ADR-0040]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn run_member(mut self, entry: BlockId, root: ExprId, params: &[PatId], abi: Ty) -> MirBody {
        let written = params.len();
        let Ty::Fn {
            params: abi_params, ..
        } = abi
        else {
            ice!("the ABI signature of a member body to be a function type")
        };
        let hidden = abi_params
            .len()
            .checked_sub(written)
            .unwrap_or_else(|| ice!("the ABI signature of a member body to hold its parameters"));

        for ty in &abi_params[..hidden] {
            self.hidden_parameter(ty.clone());
        }

        for (pat, ty) in params.iter().zip(&abi_params[hidden..]) {
            self.parameter(*pat, ty.clone());
        }

        let value = self.expr(root);
        let span = self.span_expr(root);

        self.seal(Terminator::Return {
            value: Operand::Local(value),
            span,
        });

        self.builder.finish(entry)
    }

    /// Lowers the body of one function declared inside a body and finishes it.
    ///
    /// A function declared inside a body captures nothing: it is given its own parameters only,
    /// and there is no environment to bind.
    fn run(mut self, entry: BlockId, root: ExprId, params: &[PatId]) -> MirBody {
        for pat in params {
            let ty = self.checked.pat_type(*pat).cloned().unwrap_or(Ty::Error);

            self.parameter(*pat, ty);
        }

        let value = self.expr(root);
        let span = self.span_expr(root);
        self.seal(Terminator::Return {
            value: Operand::Local(value),
            span,
        });

        self.builder.finish(entry)
    }

    /// Lowers the code of one lambda and finishes it.
    ///
    /// The first statements of the entry block bind what the lambda captured: one slot per
    /// capture, assigned from `Rvalue::Capture`, which is what a read of the captured binding
    /// lowers to. Then the parameters are bound and the body is lowered, as in a body.
    fn run_lambda(
        mut self,
        entry: BlockId,
        root: ExprId,
        params: &[LambdaParam],
        capture_pats: &[PatId],
    ) -> MirBody {
        let mut captures = Vec::with_capacity(capture_pats.len());

        for (index, pat) in capture_pats.iter().enumerate() {
            let span = self.span_pat(*pat);
            let ty = self.checked.pat_type(*pat).cloned().unwrap_or(Ty::Error);
            let name = match &self.body[*pat] {
                Pat::Bind(name) => Some(name.clone()),
                Pat::Wildcard
                | Pat::Missing
                | Pat::Literal(_)
                | Pat::Path(_)
                | Pat::Constructor { .. } => {
                    ice!(
                        "the lowering met a lambda that captures a pattern that binds no name, \
                         and the free-variable analysis collected it"
                    )
                },
            };
            let slot = self.slot(span, name.clone(), ty.clone());

            self.assign(
                Place::Local(slot),
                Rvalue::Capture {
                    index: index as u32,
                },
                span,
            );

            self.pat_slots.insert(*pat, slot);
            captures.push(CaptureData { name, ty, span });
        }

        for param in params {
            let ty = self
                .checked
                .pat_type(param.pat)
                .cloned()
                .unwrap_or(Ty::Error);

            self.parameter(param.pat, ty);
        }

        let value = self.expr(root);
        let span = self.span_expr(root);
        self.seal(Terminator::Return {
            value: Operand::Local(value),
            span,
        });

        self.builder.captures(captures).finish(entry)
    }

    /// Lowers one expression into a slot of its own, and answers that slot.
    fn expr(&mut self, expr: ExprId) -> LocalId {
        if let Some(slot) = self.slots.get(expr) {
            return *slot;
        }

        let span = self.span_expr(expr);
        let ty = self.checked.expr_type(expr).cloned().unwrap_or(Ty::Error);
        let slot = self.slot(span, None, ty);
        let node = self.body[expr].clone();

        // An `if` writes its slot in every arm of it: the slot is the value the arms agree on,
        // and the statements of an arm are the statements of a block of its own.
        if let Expr::If { .. } = &node {
            self.if_expr(slot, &node, span);
            self.slots.insert(expr, slot);

            return slot;
        }

        // A `match` writes its slot in the body of every arm, the same way.
        if let Expr::Match { .. } = &node {
            self.match_expr(slot, &node, span);
            self.slots.insert(expr, slot);

            return slot;
        }

        // A field read may need a selector: a label every constructor declares is projected
        // from whichever representation the value has, which is a choice of blocks.
        if let Expr::Field { receiver, field } = &node {
            self.field_expr(slot, *receiver, field, span);
            self.slots.insert(expr, slot);

            return slot;
        }

        // A call of a selector is a field read of its argument.
        if let Expr::Call { callee, args, .. } = &node
            && let Some(ValueMember::Selector(loc)) = self.checked.value_member(*callee).cloned()
        {
            self.selector_expr(slot, &loc, args, span);
            self.slots.insert(expr, slot);

            return slot;
        }

        // A nullary constructor written where a value belongs is the value it makes.
        if let Expr::Path(_) = &node
            && let Some(ValueMember::Constructor(loc)) = self.checked.value_member(expr).cloned()
            && let Some(shape) = self.data(&loc.data)
            && let Some(constructor) = shape.constructor_named(&loc.name)
            && shape.full_field_count(constructor) == 0
        {
            self.assign(
                Place::Local(slot),
                Rvalue::Data {
                    data: loc.data.clone(),
                    constructor: constructor as u32,
                    fields: Vec::new(),
                },
                span,
            );
            self.slots.insert(expr, slot);

            return slot;
        }

        // A lambda lifts its code into the body's lambda arena and writes a closure in its
        // place: the closure is the value of the expression.
        if let Expr::Lambda { .. } = &node {
            let rvalue = self.lambda(expr, &node);

            self.assign(Place::Local(slot), rvalue, span);
            self.slots.insert(expr, slot);

            return slot;
        }

        let rvalue = self.rvalue(&node);

        self.assign(Place::Local(slot), rvalue, span);
        self.slots.insert(expr, slot);

        slot
    }

    /// Lowers a lambda: its code, lifted into a body of its own, and the closure value.
    ///
    /// The captures the HIR found are the operands of the closure, read in this frame; the code
    /// is lowered into a body of its own, whose reads of the captured bindings are
    /// `Rvalue::Capture` ([ADR-0026]).
    ///
    /// [adr-0026]: ../../docs/adr/0026-closure-representation.md
    fn lambda(&mut self, expr: ExprId, node: &Expr) -> Rvalue {
        let Expr::Lambda {
            params,
            body,
            captures,
        } = node
        else {
            ice!("the lowering met an expression that is not a lambda in the rule of a lambda")
        };

        let ty = self.checked.expr_type(expr).cloned().unwrap_or(Ty::Error);

        // The operands the closure is made of: where the captured bindings hold in this frame.
        let mut operands = Vec::with_capacity(captures.len());

        for pat in captures {
            match self.pat_slots.get(*pat) {
                Some(slot) => operands.push(Operand::Local(*slot)),
                None => {
                    ice!(
                        "the lowering met a lambda that captures a binding no pattern of the \
                         enclosing body binds"
                    )
                },
            }
        }

        // The lambda takes its place in the order the walk wrote it, before its own body is
        // lowered: a lambda written inside it takes the next place, and the body of this one is
        // filled in after the walk of everything it writes is over.
        let id = LambdaId::new(self.lambdas.len() as u32);
        let function = FunctionLoc::Lifted {
            origin: self.origin.clone(),
            id: LiftedId::Lambda(id),
        };

        self.lambdas.push(None);

        let mut builder = BodyBuilder::new(function, ty).param_names(param_names(
            self.body,
            &params.iter().map(|param| param.pat).collect::<Vec<_>>(),
        ));
        let entry = open_block(&mut builder);
        let lowerer = Lowerer {
            origin: self.origin.clone(),
            module: self.module,
            body: self.body,
            source_map: self.source_map,
            checked: self.checked,
            deps: self.deps,
            resolution: self.resolution,
            walk: &mut *self.walk,
            builder,
            lambdas: &mut *self.lambdas,
            slots: ArenaMap::default(),
            pat_slots: ArenaMap::default(),
            current: entry,
            stmts: Vec::new(),
            receiver: None,
            dictionaries: Vec::new(),
            local_impl_dictionaries: FxHashMap::default(),
            is_member: false,
            member_impl: None,
        };

        let lowered = lowerer.run_lambda(entry, *body, params, captures);

        self.lambdas[id.index()] = Some(lowered);

        Rvalue::Closure {
            lambda: id,
            captures: operands,
        }
    }

    /// Lowers one node of the HIR.
    ///
    /// Every arm is a node the check accepted: a node the language does not have is one the
    /// check reported, and a body it reported about is not lowered.
    fn rvalue(&mut self, node: &Expr) -> Rvalue {
        match node {
            Expr::Missing => {
                ice!("the lowering met an expression that is not there, and the body checks clean")
            },
            Expr::Path(path) => {
                let path = self.body[*path].clone();
                self.value_path(&path)
            },
            Expr::Literal(Literal::Int(value)) => {
                if !(INT_MIN..=INT_MAX).contains(value) {
                    ice!(
                        "the lowering met the `Int` literal `{value}`, which does not fit the \
                         31-bit representation, and the check accepted it"
                    );
                }

                Rvalue::Const(Const::Int(*value as i32))
            },
            Expr::Literal(Literal::Bool(value)) => Rvalue::Const(Const::Bool(*value)),
            Expr::Literal(Literal::Str(value)) => Rvalue::Const(Const::Str(value.clone())),
            Expr::Call { callee, args, .. } => {
                if let Some(ValueMember::Constructor(loc)) =
                    self.checked.value_member(*callee).cloned()
                {
                    return self.constructor_call(&loc, args);
                }

                // A call of a function the compiler implements is the operation itself, and
                // not a call of a body ([ADR-0018]).
                //
                // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
                if let Some(op) = self.builtin_prim(*callee) {
                    let args = args
                        .iter()
                        .map(|arg| Operand::Local(self.expr(*arg)))
                        .collect();

                    return Rvalue::Prim { op, args };
                }

                let mut lowered = Vec::with_capacity(args.len());

                for arg in args {
                    lowered.push(Operand::Local(self.expr(*arg)));
                }

                let (callee, mut dictionaries) = self.callee(*callee);

                // The hidden dictionaries are the first parameters of the callee, before the
                // arguments the call writes ([ADR-0037]).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                dictionaries.append(&mut lowered);

                Rvalue::Call {
                    callee,
                    args: dictionaries,
                }
            },
            // A field read is lowered by `Lowerer::field_expr`, which `Lowerer::expr` calls
            // before this; one met here is a gap of that rule.
            Expr::Field { field, .. } => {
                ice!(
                    "the lowering met the field read `{field:?}` outside the rule that reads \
                     one"
                )
            },
            Expr::Binary { lhs, op, rhs } => self.binary(*lhs, *op, *rhs),
            Expr::Unary { op, operand } => self.unary(*op, *operand),
            Expr::Let { pat, expr, body } => {
                let bound = self.expr(*expr);
                self.bind(*pat, bound);
                let value = self.expr(*body);

                Rvalue::Use(Operand::Local(value))
            },
            // An `if` writes its slot in every arm of it, and the arms are blocks of their own:
            // it is lowered by `Lowerer::if_expr`, which `Lowerer::expr` calls before this.
            Expr::If { .. } => {
                ice!("the lowering met an `if` outside the rule that reads an `if`")
            },
            // A lambda is lowered by the rule that reads one, which `Lowerer::expr` calls before
            // this; a lambda met here is a gap of that rule.
            Expr::Lambda { .. } => {
                ice!("the lowering met a lambda outside the rule that reads one")
            },
            // A `local` is where the functions it declares are lowered, and what the expression
            // computes is what stands after the `in`: a declaration is not a value.
            Expr::Local { items, body: inner } => {
                // The dictionaries of the impls the block declares are built before the
                // expression they are visible in, and in the order the block writes them
                // ([ADR-0036]).
                //
                // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                for item in items {
                    let LocalDefId::Impl(implementation) = item else {
                        continue;
                    };
                    let operand = self.local_dictionary(*implementation);

                    self.local_impl_dictionaries
                        .insert(*implementation, operand);
                }

                let value = self.expr(*inner);

                Rvalue::Use(Operand::Local(value))
            },
            // A `match` is lowered by the rule that reads one, which `Lowerer::expr` calls
            // before this; a match met here is a gap of that rule.
            Expr::Match { .. } => {
                ice!("the lowering met a `match` outside the rule that reads one")
            },
        }
    }

    /// Lowers a `match` into the blocks of it, writing `slot` in the body of every arm.
    ///
    /// The value is evaluated once, in the block control is in. Each arm is a chain of tests
    /// that falls to the next arm where one fails and reaches the body of the arm where every
    /// one holds; the body writes the slot and goes to the block the arms meet in. The chain is
    /// the selector of [ADR-0040] as well: a constructor pattern tests the tag and projects the
    /// fields its subpatterns read.
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn match_expr(&mut self, slot: LocalId, node: &Expr, span: Span) {
        let Expr::Match { scrutinee, arms } = node else {
            ice!("the lowering met an expression that is not a `match` in the rule of a `match`")
        };

        let scrutinee_slot = self.expr(*scrutinee);
        let join = self.open();

        // A match with no arms never gives a value back: the eliminator of an empty type.
        if arms.is_empty() {
            self.seal(Terminator::Unreachable { span });
            self.current = join;

            return;
        }

        // The last arm matching every value makes the block a failing arm would fall into
        // unreachable, and it is not written at all.
        let last_irrefutable = arms
            .last()
            .is_some_and(|arm| matches!(self.body[arm.pat], Pat::Wildcard | Pat::Bind(_)));
        let fallback = if last_irrefutable { join } else { self.open() };

        for (index, arm) in arms.iter().enumerate() {
            let last = index + 1 == arms.len();
            let irrefutable = matches!(self.body[arm.pat], Pat::Wildcard | Pat::Bind(_));
            let body = if irrefutable {
                self.current
            } else {
                self.open()
            };
            let failure = if last { fallback } else { self.open() };
            let pat_span = self.span_pat(arm.pat);

            if irrefutable {
                // A pattern that matches every value needs no test, and the block control is
                // already in is the body of the arm.
                if let Pat::Bind(name) = self.body[arm.pat].clone() {
                    let ty = self.checked.pat_type(arm.pat).cloned().unwrap_or(Ty::Error);
                    let slot = self.slot(pat_span, Some(name), ty);

                    self.assign(
                        Place::Local(slot),
                        Rvalue::Use(Operand::Local(scrutinee_slot)),
                        pat_span,
                    );
                    self.pat_slots.insert(arm.pat, slot);
                }
            } else {
                self.pattern(
                    arm.pat,
                    Operand::Local(scrutinee_slot),
                    body,
                    failure,
                    pat_span,
                );

                self.current = body;
            }

            let body_span = self.span_expr(arm.body);
            let value = self.expr(arm.body);

            self.assign(
                Place::Local(slot),
                Rvalue::Use(Operand::Local(value)),
                body_span,
            );
            self.seal(Terminator::Goto {
                target: BlockTarget {
                    block: join,
                    args: Vec::new(),
                },
                span: body_span,
            });

            self.current = failure;
        }

        // The block no arm reaches: a match the check found exhaustive never gets here, and
        // a match on an empty type is the eliminator that never runs. A last arm that matches
        // every value needs no such block, and its "failure" is the block the arms meet in.
        if !last_irrefutable {
            self.current = fallback;
            self.seal(Terminator::Unreachable { span });
        }

        self.current = join;
    }

    /// Lowers one pattern into a chain of tests from the current block.
    ///
    /// Every test branches to `failure` where it does not hold; the last one goes to `success`.
    /// The bindings the pattern makes are slots of the block the test that binds them is in
    /// ([`Lowerer::pattern`] is called before the body of the arm is walked).
    fn pattern(
        &mut self,
        pat: PatId,
        value: Operand,
        success: BlockId,
        failure: BlockId,
        span: Span,
    ) {
        match self.body[pat].clone() {
            Pat::Missing => {
                ice!("the lowering met a pattern that is not there, and the body checks clean")
            },
            Pat::Wildcard => {
                self.seal(Terminator::Goto {
                    target: BlockTarget {
                        block: success,
                        args: Vec::new(),
                    },
                    span,
                })
            },
            Pat::Bind(name) => {
                let ty = self.checked.pat_type(pat).cloned().unwrap_or(Ty::Error);
                let slot = self.slot(span, Some(name), ty);

                self.assign(Place::Local(slot), Rvalue::Use(value), span);
                self.pat_slots.insert(pat, slot);
                self.seal(Terminator::Goto {
                    target: BlockTarget {
                        block: success,
                        args: Vec::new(),
                    },
                    span,
                });
            },
            Pat::Literal(literal) => {
                let (op, constant) = match literal {
                    Literal::Int(value) => {
                        if !(INT_MIN..=INT_MAX).contains(&value) {
                            ice!(
                                "the lowering met the `Int` literal `{value}` in a pattern, which \
                                 does not fit the 31-bit representation, and the check accepted it"
                            );
                        }

                        (PrimOp::IntEq, Const::Int(value as i32))
                    },
                    Literal::Bool(value) => (PrimOp::BoolEq, Const::Bool(value)),
                    Literal::Str(value) => (PrimOp::StringEq, Const::Str(value.clone())),
                };
                let boolean = Ty::adt(self.deps.builtins().boolean().clone());
                let condition = self.slot(span, None, boolean);

                self.assign(
                    Place::Local(condition),
                    Rvalue::Prim {
                        op,
                        args: vec![value, Operand::Const(constant)],
                    },
                    span,
                );
                self.seal(Terminator::Branch {
                    cond: Operand::Local(condition),
                    then_: BlockTarget {
                        block: success,
                        args: Vec::new(),
                    },
                    else_: BlockTarget {
                        block: failure,
                        args: Vec::new(),
                    },
                    span,
                });
            },
            Pat::Path(_) => {
                let (data, constructor) = self.pattern_constructor(pat, span);

                if !self.tag_test(&data, constructor, value, success, failure, span) {
                    self.seal(Terminator::Goto {
                        target: BlockTarget {
                            block: success,
                            args: Vec::new(),
                        },
                        span,
                    });
                }
            },
            Pat::Constructor { args, .. } => {
                let (data, constructor) = self.pattern_constructor(pat, span);
                let fields = self.pattern_fields(pat, &args, span);

                if fields.is_empty() {
                    if !self.tag_test(&data, constructor, value, success, failure, span) {
                        self.seal(Terminator::Goto {
                            target: BlockTarget {
                                block: success,
                                args: Vec::new(),
                            },
                            span,
                        });
                    }

                    return;
                }

                // A closed single-constructor type needs no tag, and its fields are projected
                // in the block the pattern already stands in. Any other type gets a block after
                // the test, which is where the projections and the subpatterns go.
                let needs_tag = self
                    .data(&data)
                    .is_none_or(|shape| !shape.is_single_constructor_closed());

                if needs_tag {
                    let continuation = self.open();

                    self.tag_test(
                        &data,
                        constructor,
                        value.clone(),
                        continuation,
                        failure,
                        span,
                    );
                    self.current = continuation;
                }

                for (index, (field, subpat)) in fields.iter().enumerate() {
                    let last = index + 1 == fields.len();
                    let next = if last { success } else { self.open() };
                    let ty = self.checked.pat_type(*subpat).cloned().unwrap_or(Ty::Error);
                    let field_span = self.span_pat(*subpat);
                    let slot = self.slot(field_span, None, ty);

                    self.assign(
                        Place::Local(slot),
                        Rvalue::Field {
                            data: data.clone(),
                            constructor: Some(constructor as u32),
                            field: *field,
                            value: value.clone(),
                        },
                        field_span,
                    );
                    self.pattern(*subpat, Operand::Local(slot), next, failure, field_span);

                    if !last {
                        self.current = next;
                    }
                }
            },
        }
    }

    /// Tests that a value was built with one constructor, where the data type has more than
    /// one representation to tell apart.
    ///
    /// The test is the tag comparison of [ADR-0040]. A closed single-constructor type needs no
    /// tag, and no test is written: the answer says whether one was.
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn tag_test(
        &mut self,
        data: &AdtRef,
        constructor: usize,
        value: Operand,
        success: BlockId,
        failure: BlockId,
        span: Span,
    ) -> bool {
        let Some(shape) = self.data(data) else {
            ice!("the lowering met a pattern of a data type with no resolved shape")
        };

        if shape.is_single_constructor_closed() {
            return false;
        }

        let boolean = Ty::adt(self.deps.builtins().boolean().clone());
        let condition = self.slot(span, None, boolean);

        self.assign(
            Place::Local(condition),
            Rvalue::IsConstructor {
                data: data.clone(),
                constructor: constructor as u32,
                value,
            },
            span,
        );
        self.seal(Terminator::Branch {
            cond: Operand::Local(condition),
            then_: BlockTarget {
                block: success,
                args: Vec::new(),
            },
            else_: BlockTarget {
                block: failure,
                args: Vec::new(),
            },
            span,
        });

        true
    }

    /// The subpatterns of a constructor pattern, by their place in the full field list.
    fn pattern_fields(&self, pat: PatId, args: &[PatArg], span: Span) -> Vec<(u32, PatId)> {
        let (data, constructor) = self.pattern_constructor(pat, span);
        let Some(shape) = self.data(&data) else {
            ice!("the lowering met a pattern of a data type with no resolved shape")
        };
        let mut fields: Vec<Option<PatId>> = vec![None; shape.full_field_count(constructor)];
        let named = args.iter().any(|arg| matches!(arg, PatArg::Named { .. }));

        if named {
            for arg in args {
                let PatArg::Named { name, pat } = arg else {
                    continue;
                };
                let Some(field) = shape.field_index(constructor, name) else {
                    ice!(
                        "the lowering met a named pattern argument the check accepted with no \
                         field of that name"
                    )
                };

                fields[field] = Some(*pat);
            }
        } else {
            for (field, arg) in args.iter().enumerate().take(fields.len()) {
                fields[field] = Some(arg.pat());
            }
        }

        fields
            .into_iter()
            .enumerate()
            .filter_map(|(field, pat)| pat.map(|pat| (field as u32, pat)))
            .collect()
    }

    /// The data type and the constructor a pattern matches.
    fn pattern_constructor(&self, pat: PatId, span: Span) -> (AdtRef, usize) {
        let Some(member) = self.checked.pattern_member(pat) else {
            ice!("the lowering met a pattern whose path the check did not resolve")
        };

        match member {
            PatternMember::Constructor(loc) => {
                let Some(shape) = self.data(&loc.data) else {
                    ice!("the lowering met a pattern of a data type with no resolved shape")
                };
                let Some(constructor) = shape.constructor_named(&loc.name) else {
                    ice!(
                        "the lowering met a pattern of a constructor the data type does not declare"
                    )
                };

                (loc.data.clone(), constructor)
            },
            PatternMember::TypePattern(loc) => {
                let data = AdtRef::Module(loc.data.clone());
                let Some(shape) = self.data(&data) else {
                    ice!("the lowering met a pattern of a data type with no resolved shape")
                };
                let Some(constructor) = shape.type_pattern_constructor() else {
                    ice!("the lowering met a type pattern of a data type that exposes none")
                };

                let _ = span;

                (data, constructor)
            },
        }
    }

    /// Lowers a field read: a header field is a direct projection, and a repeated label is
    /// projected from the constructor the value turns out to have.
    fn field_expr(&mut self, slot: LocalId, receiver: ExprId, field: &Name, span: Span) {
        let value = self.expr(receiver);
        let receiver_ty = self
            .checked
            .expr_type(receiver)
            .cloned()
            .unwrap_or(Ty::Error);
        let Ty::Adt { adt, .. } = receiver_ty else {
            ice!(
                "the lowering met a field read the check accepted on a type that is not a data type"
            )
        };

        self.project_label(slot, &adt, field, value, span);
    }

    /// Lowers a call of a selector: the projection of its single argument.
    fn selector_expr(&mut self, slot: LocalId, loc: &SelectorLoc, args: &[ExprId], span: Span) {
        let [argument] = args else {
            ice!("the lowering met a selector call with an arity the check accepted")
        };
        let value = self.expr(*argument);

        self.project_label(slot, &loc.data, &loc.label, value, span);
    }

    /// Writes the value of a total label into `slot`.
    ///
    /// A header field stands at the same place in every representation, so it is projected
    /// from the type itself. A repeated label is not: the selector branches on the tag and
    /// projects the field of the constructor the value has ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn project_label(
        &mut self,
        slot: LocalId,
        data: &AdtRef,
        label: &Name,
        value: LocalId,
        span: Span,
    ) {
        let Some(shape) = self.data(data) else {
            ice!("the lowering met a field read of a data type with no resolved shape")
        };
        let span_local = span;

        if let Some(field) = shape
            .header()
            .iter()
            .position(|field| field.label.as_ref() == Some(label))
        {
            self.assign(
                Place::Local(slot),
                Rvalue::Field {
                    data: data.clone(),
                    constructor: None,
                    field: field as u32,
                    value: Operand::Local(value),
                },
                span_local,
            );

            return;
        }

        if shape.is_single_constructor_closed() {
            let Some(field) = shape.field_index(0, label) else {
                ice!(
                    "the lowering met a field read the check accepted of a label that is not total"
                )
            };

            self.assign(
                Place::Local(slot),
                Rvalue::Field {
                    data: data.clone(),
                    constructor: Some(0),
                    field: field as u32,
                    value: Operand::Local(value),
                },
                span_local,
            );

            return;
        }

        let count = shape.constructors().len();
        let mut bodies = Vec::with_capacity(count);
        let mut tests = Vec::with_capacity(count.saturating_sub(1));

        for index in 0..count {
            bodies.push(self.open());

            if index + 1 < count {
                tests.push(self.open());
            }
        }

        let join = self.open();
        let boolean = Ty::adt(self.deps.builtins().boolean().clone());

        for constructor in 0..count {
            if constructor > 0 {
                self.current = tests[constructor - 1];
            }

            if constructor + 1 < count {
                let condition = self.slot(span, None, boolean.clone());

                self.assign(
                    Place::Local(condition),
                    Rvalue::IsConstructor {
                        data: data.clone(),
                        constructor: constructor as u32,
                        value: Operand::Local(value),
                    },
                    span,
                );
                self.seal(Terminator::Branch {
                    cond: Operand::Local(condition),
                    then_: BlockTarget {
                        block: bodies[constructor],
                        args: Vec::new(),
                    },
                    else_: BlockTarget {
                        block: tests[constructor],
                        args: Vec::new(),
                    },
                    span,
                });
            } else {
                bodies[constructor] = self.current;
            }

            self.current = bodies[constructor];

            let Some(field) = shape.field_index(constructor, label) else {
                ice!(
                    "the lowering met a field read the check accepted of a label that is not total"
                )
            };

            self.assign(
                Place::Local(slot),
                Rvalue::Field {
                    data: data.clone(),
                    constructor: Some(constructor as u32),
                    field: field as u32,
                    value: Operand::Local(value),
                },
                span,
            );
            self.seal(Terminator::Goto {
                target: BlockTarget {
                    block: join,
                    args: Vec::new(),
                },
                span,
            });
        }

        self.current = join;
    }

    /// Lowers a call of a constructor: the arguments, and the data value they make.
    fn constructor_call(&mut self, loc: &ConstructorLoc, args: &[ExprId]) -> Rvalue {
        let Some(shape) = self.data(&loc.data) else {
            ice!("the lowering met a constructor call of a data type with no resolved shape")
        };
        let Some(constructor) = shape.constructor_named(&loc.name) else {
            ice!(
                "the lowering met a constructor call the check accepted of a constructor that is not declared"
            )
        };
        let count = shape.full_field_count(constructor);

        if args.len() != count {
            ice!("the lowering met a constructor call with an arity the check accepted")
        }

        let fields = args
            .iter()
            .map(|arg| Operand::Local(self.expr(*arg)))
            .collect();

        Rvalue::Data {
            data: loc.data.clone(),
            constructor: constructor as u32,
            fields,
        }
    }

    /// Lowers an `if` into the blocks of it, writing `slot` in every arm.
    ///
    /// Every condition is evaluated in the block control reaches it in and branches to the
    /// block of the arm it selects and to the block of the next condition --- or, for the last
    /// one, to the block of the expression selected when nothing holds. Every arm writes the
    /// slot of the expression and goes to the block the arms meet in, and what is written after
    /// the `if` is written there.
    ///
    /// An `if` without an `else` selects no value: the block control falls into writes the unit
    /// the expression is, and the arms are `Unit` like it. The block is written like any other
    /// arm of the choice, so what is written after the `if` reads one slot however many arms
    /// the choice has.
    fn if_expr(&mut self, slot: LocalId, node: &Expr, span: Span) {
        let Expr::If {
            cond,
            then_,
            arms,
            otherwise,
        } = node
        else {
            ice!("the lowering met an expression that is not an `if` in the rule of an `if`")
        };

        // The conditions and the expressions they select, in the order they are written: the
        // first condition is the one the current block evaluates.
        let mut branches = Vec::with_capacity(1 + arms.len());
        branches.push((*cond, *then_));
        branches.extend(arms.iter().map(|arm| (arm.cond, arm.body)));

        // Every arm is a block, every condition after the first is a block of its own --- the
        // condition is evaluated after the arm before it failed, and the block it is evaluated
        // in is the one that branches --- and the expression selected when nothing holds is a
        // block after them. The block the arms meet in is opened last.
        let mut bodies = Vec::with_capacity(branches.len());
        let mut conditions = Vec::with_capacity(branches.len().saturating_sub(1));

        for index in 0..branches.len() {
            bodies.push(self.open());

            if index + 1 < branches.len() {
                conditions.push(self.open());
            }
        }

        let other = self.open();
        let join = self.open();

        // The first condition is evaluated where control already is, and what stands after it
        // is the block of the next condition, or the last expression when there is none.
        let value = self.expr(branches[0].0);
        let next = conditions.first().copied().unwrap_or(other);

        self.seal(Terminator::Branch {
            cond: Operand::Local(value),
            then_: BlockTarget {
                block: bodies[0],
                args: Vec::new(),
            },
            else_: BlockTarget {
                block: next,
                args: Vec::new(),
            },
            span: self.span_expr(branches[0].0),
        });

        // Every condition after the first is evaluated in the block the one before it failed
        // into.
        for (index, (condition, _)) in branches.iter().enumerate().skip(1) {
            self.current = conditions[index - 1];

            let value = self.expr(*condition);
            let next = conditions.get(index).copied().unwrap_or(other);

            self.seal(Terminator::Branch {
                cond: Operand::Local(value),
                then_: BlockTarget {
                    block: bodies[index],
                    args: Vec::new(),
                },
                else_: BlockTarget {
                    block: next,
                    args: Vec::new(),
                },
                span: self.span_expr(*condition),
            });
        }

        // Every arm writes the slot of the expression and goes to the block the arms meet in.
        for (index, (_, body)) in branches.iter().enumerate() {
            self.current = bodies[index];

            let span = self.span_expr(*body);
            let value = self.expr(*body);

            self.assign(Place::Local(slot), Rvalue::Use(Operand::Local(value)), span);
            self.seal(Terminator::Goto {
                target: BlockTarget {
                    block: join,
                    args: Vec::new(),
                },
                span,
            });
        }

        // The expression selected when no condition holds: the walk of it, or --- an `if`
        // without an `else` --- the unit the expression is.
        self.current = other;

        let end = match otherwise {
            Some(otherwise) => {
                let span = self.span_expr(*otherwise);
                let value = self.expr(*otherwise);

                self.assign(Place::Local(slot), Rvalue::Use(Operand::Local(value)), span);

                span
            },
            None => {
                self.assign(Place::Local(slot), Rvalue::Const(Const::Unit), span);

                span
            },
        };

        self.seal(Terminator::Goto {
            target: BlockTarget {
                block: join,
                args: Vec::new(),
            },
            span: end,
        });

        self.current = join;
    }

    /// Binds a parameter of the body: a value, and the slot it is bound to.
    ///
    /// `abi` is the type the parameter crosses the ABI as, which for a member of an impl is the
    /// class's declared type and not the impl's instantiation of it: the slot the pattern binds
    /// keeps the checked type, and selection converts one to the other where it defines the
    /// value ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn parameter(&mut self, pat: PatId, abi: Ty) {
        let span = self.span_pat(pat);
        let ty = self.checked.pat_type(pat).cloned().unwrap_or(Ty::Error);
        let value = self.builder.param(ValueData { span, ty: abi });

        self.binding(pat, Rvalue::Use(Operand::Value(value)), span, ty);
    }

    /// Binds a hidden dictionary parameter: a value, and the slot a call reads it from.
    ///
    /// The first hidden parameter of a member is the dictionary of its class, which the body
    /// reads its other members through; the rest are the dictionaries of the constraints the
    /// declaration binds, in the order the check numbers them ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn hidden_parameter(&mut self, ty: Ty) {
        let span = Span::dummy();
        let value = self.builder.param(ValueData {
            span,
            ty: ty.clone(),
        });
        let slot = self.slot(span, None, ty);

        self.assign(Place::Local(slot), Rvalue::Use(Operand::Value(value)), span);

        if self.receiver.is_none() && self.is_member {
            self.receiver = Some(slot);
        } else {
            self.dictionaries.push(slot);
        }
    }

    /// Binds the pattern of a `let` to the slot of the expression it is bound to.
    fn bind(&mut self, pat: PatId, source: LocalId) {
        let span = self.span_pat(pat);
        let ty = self.checked.pat_type(pat).cloned().unwrap_or(Ty::Error);

        self.binding(pat, Rvalue::Use(Operand::Local(source)), span, ty);
    }

    /// Binds a pattern to the value of an rvalue, where the pattern binds a name.
    fn binding(&mut self, pat: PatId, rvalue: Rvalue, span: Span, ty: Ty) {
        match &self.body[pat] {
            Pat::Bind(name) => {
                let slot = self.slot(span, Some(name.clone()), ty);
                self.assign(Place::Local(slot), rvalue, span);
                self.pat_slots.insert(pat, slot);
            },
            Pat::Wildcard => {},
            Pat::Missing => {
                ice!("the lowering met a pattern that is not there, and the body checks clean")
            },
            Pat::Literal(_) | Pat::Path(_) | Pat::Constructor { .. } => {
                ice!(
                    "the lowering met a pattern that is not a binding or a wildcard, and the \
                     check accepted it"
                )
            },
        }
    }

    /// Lowers a path written where a value belongs.
    ///
    /// The check resolves the paths of a body, and a body it reported about is not lowered: a
    /// path here is one whose root and whose imports the check already read, and what the walk
    /// answers is what the check answered.
    fn value_path(&mut self, path: &PathData) -> Rvalue {
        match path.anchor.clone() {
            // A binding of the body: the slot the binding was given.
            PathAnchor::Binding(pat) => {
                match self.pat_slots.get(pat) {
                    Some(slot) => Rvalue::Use(Operand::Local(*slot)),
                    None => {
                        ice!(
                            "the lowering met a read of the binding `{}`, which no pattern of the body \
                     binds",
                            path.name(),
                        )
                    },
                }
            },
            // A type variable and an entity declared inside the body are not values the
            // language has, and a name of another namespace is what the check reported.
            PathAnchor::TypeVar(_) | PathAnchor::Bound(_) | PathAnchor::Local(_) => {
                ice!(
                    "the lowering met the path `{}` where a value belongs, and the check accepted \
                 it",
                    path.name(),
                )
            },
            // A name of the project: what the check resolved it to, read the same way here.
            PathAnchor::Item(_) | PathAnchor::Use(_) | PathAnchor::Project(_) => {
                let (entity, _) =
                    self.walk
                        .entity_of(self.module, self.resolution, path, Namespace::Value);

                match entity {
                    // A function, a constant, or a data type written where a value belongs: the
                    // check rejects a name that denotes no value, and the language has no value
                    // of an entity yet.
                    Some(entity) => {
                        ice!(
                            "the lowering met the path `{}`, which resolves to `{:?}`, where a value \
                         belongs",
                            path.name(),
                            entity.item,
                        )
                    },
                    None => {
                        ice!(
                            "the lowering met the path `{}`, which resolves to nothing, and the \
                         check accepted it",
                            path.name(),
                        )
                    },
                }
            },
            PathAnchor::Unresolved => {
                ice!(
                    "the lowering met the path `{}`, which the lowering anchored to nothing, and the \
                 check accepted it",
                    path.name(),
                )
            },
        }
    }

    /// Resolves the callee of a call, and the dictionaries it is passed first.
    fn callee(&mut self, expr: ExprId) -> (Callee, Vec<Operand>) {
        let Expr::Path(path) = self.body[expr].clone() else {
            // A callee that is not a name is a value that is called: a word held in a slot.
            return (
                Callee::Indirect(Operand::Local(self.expr(expr))),
                Vec::new(),
            );
        };

        let path = self.body[path].clone();

        match path.anchor.clone() {
            PathAnchor::Binding(pat) => {
                match self.pat_slots.get(pat) {
                    Some(slot) => (Callee::Indirect(Operand::Local(*slot)), Vec::new()),
                    None => {
                        ice!(
                            "the lowering met a call of the binding `{}`, which no pattern of the body \
                     binds",
                            path.name(),
                        )
                    },
                }
            },
            PathAnchor::Local(LocalDefId::Function(local)) => {
                (
                    Callee::Direct(FunctionLoc::Lifted {
                        origin: self.origin.clone(),
                        id: LiftedId::Local(local),
                    }),
                    Vec::new(),
                )
            },
            PathAnchor::Local(LocalDefId::Const(_)) => {
                ice!(
                    "the lowering met a call of the constant `{}`, and the check accepted it",
                    path.name(),
                )
            },
            _ => {
                // A method called through its class is dispatched through the dictionary the
                // call writes first ([ADR-0037] §10.1).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                if let Some(method) = self.checked.dictionary_method(expr).cloned() {
                    return self.dictionary_method_callee(method, expr);
                }

                match self.checked.value_member(expr).cloned() {
                    Some(ValueMember::Member(member)) => {
                        return self.member_callee(member, expr);
                    },
                    Some(ValueMember::Binder {
                        binder,
                        member,
                        superclass,
                    }) => {
                        return self.binder_callee(binder, member, superclass, expr);
                    },
                    _ => {},
                }

                let (entity, _) =
                    self.walk
                        .entity_of(self.module, self.resolution, &path, Namespace::Value);
                let dictionaries = self.evidence(expr);

                match entity {
                    Some(entity) => {
                        match BodyLoc::try_from(entity.item.clone()) {
                            Ok(BodyLoc::Function(loc)) => {
                                // A call of an expected declaration runs the body the project
                                // pairs with it. The pairing is a value of the project, and the
                                // call the lowering writes names the function that runs.
                                let expected = BodyEntityLoc {
                                    module: entity.module,
                                    item: BodyLoc::Function(loc),
                                };
                                let function = self
                                    .deps
                                    .actuals()
                                    .actual_of(&expected)
                                    .cloned()
                                    .unwrap_or(expected);

                                (Callee::Direct(FunctionLoc::Entity(function)), dictionaries)
                            },
                            _ => {
                                ice!(
                                    "the lowering met a call of `{}`, which is not a function, and the \
                             check accepted it",
                                    path.name(),
                                )
                            },
                        }
                    },
                    None => {
                        ice!(
                            "the lowering met a call of `{}`, which resolves to nothing, and the \
                         check accepted it",
                            path.name(),
                        )
                    },
                }
            },
        }
    }

    /// Resolves a call of a class or impl member ([ADR-0037]).
    ///
    /// A member body reads the member through the dictionary the body was entered with, so that
    /// the impl's override is what the call sees ([ADR-0040]). A method of a direct superclass
    /// is read through the superclass dictionary, which is a field of the receiver before the
    /// methods ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn member_callee(
        &mut self,
        member: mlkc_hir_def::MemberLoc,
        expr: ExprId,
    ) -> (Callee, Vec<Operand>) {
        let Some(receiver) = self.receiver else {
            ice!(
                "the lowering met a call of the member `{}` from a body that is not a member",
                member.name,
            )
        };
        let BodyLoc::Member(caller) = &self.origin.item else {
            ice!(
                "the lowering met a call of the member `{}` from a body that is not a member",
                member.name,
            )
        };
        let (class, receiver_args) = match &caller.owner {
            MemberOwner::Class(class) => {
                let shape = self
                    .deps
                    .types(class.module)
                    .and_then(|types| types.class(class))
                    .unwrap_or_else(|| ice!("a class the check read to have a shape"));

                (class.clone(), shape.parameters().to_vec())
            },
            MemberOwner::Impl(implementation) => {
                let head = self
                    .deps
                    .types(implementation.module)
                    .and_then(|types| types.implementation(implementation))
                    .and_then(|shape| shape.head().cloned())
                    .unwrap_or_else(|| ice!("an impl the check read to have a head"));

                (head.class().clone(), head.args().to_vec())
            },
        };
        let class_shape = self
            .deps
            .types(class.module)
            .and_then(|types| types.class(&class))
            .cloned()
            .unwrap_or_else(|| ice!("a class the check read to have a shape"));
        let (dictionary_args, dispatch_class, dispatch_shape, position, dictionary) =
            if let Some(position) = class_shape
                .methods()
                .iter()
                .position(|method| method.member().name == member.name)
            {
                (
                    receiver_args.clone(),
                    class.clone(),
                    class_shape.clone(),
                    position,
                    Operand::Local(receiver),
                )
            } else {
                let mut found = None;

                for (index, superclass) in class_shape.superclasses().iter().enumerate() {
                    let args: Vec<Ty> = superclass
                        .args()
                        .iter()
                        .map(|arg| arg.substitute(class_shape.parameters(), &receiver_args))
                        .collect();
                    let super_class = superclass.class().clone();
                    let Some(super_shape) = self
                        .deps
                        .types(super_class.module)
                        .and_then(|types| types.class(&super_class))
                        .cloned()
                    else {
                        continue;
                    };

                    if let Some(position) = super_shape
                        .methods()
                        .iter()
                        .position(|method| method.member().name == member.name)
                    {
                        found = Some((index, super_class, super_shape, position, args));
                        break;
                    }
                }

                let Some((index, super_class, super_shape, position, args)) = found else {
                    ice!(
                        "the lowering met a call of the member `{}`, which the class and its \
                         superclasses do not declare",
                        member.name,
                    )
                };
                let ty = Ty::Dict {
                    class: super_class.clone(),
                    args: args.clone(),
                };
                let span = Span::dummy();
                let slot = self.slot(span, None, ty);

                self.assign(
                    Place::Local(slot),
                    Rvalue::DictionaryField {
                        class: class.clone(),
                        dictionary: Operand::Local(receiver),
                        index: index as u32,
                    },
                    span,
                );

                (
                    args,
                    super_class,
                    super_shape,
                    position,
                    Operand::Local(slot),
                )
            };
        let index = dispatch_shape.superclasses().len() as u32 + position as u32;
        let Ty::Fn { params, ret } = dispatch_shape.methods()[position].ty() else {
            ice!("a class method whose type is not a function type")
        };
        let receiver_ty = Ty::Dict {
            class: dispatch_class.clone(),
            args: dictionary_args,
        };
        let mut all = Vec::with_capacity(1 + params.len());

        all.push(receiver_ty);
        all.extend(params.iter().cloned());

        let mut dictionaries = vec![dictionary.clone()];

        dictionaries.extend(self.evidence(expr));

        (
            Callee::Dictionary {
                class: dispatch_class,
                dictionary,
                index,
                ty: Ty::function(all, ret.as_ref().clone()),
            },
            dictionaries,
        )
    }

    /// Resolves a call of a class's method written through the class ([ADR-0037] §10.1).
    ///
    /// The dictionary the call writes first is the class's, and the method is one field of it;
    /// the rest of the call's evidence fills the method's own constraints. A method of a direct
    /// superclass is read through the superclass dictionary the class dictionary carries before
    /// its own methods ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn dictionary_method_callee(
        &mut self,
        method: DictionaryMethod,
        expr: ExprId,
    ) -> (Callee, Vec<Operand>) {
        let class = method.class().class().clone();
        let class_args = method.class().args();
        let class_shape = self
            .deps
            .types(class.module)
            .and_then(|types| types.class(&class))
            .cloned()
            .unwrap_or_else(|| ice!("a class the check read to have a shape"));
        let mut evidence = self.evidence(expr);
        let Some(dictionary) = evidence.get(method.dictionary()).cloned() else {
            ice!(
                "the lowering met a call of the member `{}` through its class, which the check \
                 recorded no dictionary for",
                method.member().name,
            )
        };
        evidence.remove(method.dictionary());
        let (dictionary_args, dispatch_class, dispatch_shape, position, dictionary) = match method
            .superclass()
        {
            None => {
                let position = class_shape
                    .methods()
                    .iter()
                    .position(|candidate| candidate.member() == method.member())
                    .unwrap_or_else(|| {
                        ice!(
                            "the lowering met a call of the member `{}`, which the class does \
                             not declare",
                            method.member().name,
                        )
                    });

                (
                    class_args.to_vec(),
                    class.clone(),
                    class_shape,
                    position,
                    dictionary,
                )
            },
            Some(super_index) => {
                let Some(superclass) = class_shape.superclasses().get(super_index as usize) else {
                    ice!(
                        "the lowering met a call of a superclass #{super_index}, which the \
                             class does not have"
                    )
                };
                let args: Vec<Ty> = superclass
                    .args()
                    .iter()
                    .map(|arg| arg.substitute(class_shape.parameters(), class_args))
                    .collect();
                let super_class = superclass.class().clone();
                let super_shape = self
                    .deps
                    .types(super_class.module)
                    .and_then(|types| types.class(&super_class))
                    .cloned()
                    .unwrap_or_else(|| ice!("a superclass to have a shape"));
                let position = super_shape
                    .methods()
                    .iter()
                    .position(|candidate| candidate.member() == method.member())
                    .unwrap_or_else(|| {
                        ice!(
                            "the lowering met a call of the member `{}`, which the \
                                 superclass does not declare",
                            method.member().name,
                        )
                    });
                let ty = Ty::Dict {
                    class: super_class.clone(),
                    args: args.clone(),
                };
                let span = Span::dummy();
                let slot = self.slot(span, None, ty);

                self.assign(
                    Place::Local(slot),
                    Rvalue::DictionaryField {
                        class: class.clone(),
                        dictionary,
                        index: super_index,
                    },
                    span,
                );

                (
                    args,
                    super_class,
                    super_shape,
                    position,
                    Operand::Local(slot),
                )
            },
        };
        let index = dispatch_shape.superclasses().len() as u32 + position as u32;
        let Ty::Fn { params, ret } = dispatch_shape.methods()[position].ty() else {
            ice!("a class method whose type is not a function type")
        };
        let receiver = Ty::Dict {
            class: dispatch_class.clone(),
            args: dictionary_args,
        };
        let mut all = Vec::with_capacity(1 + params.len());

        all.push(receiver);
        all.extend(params.iter().cloned());

        // The dictionary is the first argument of the method, as it is for a call through a
        // binder; the rest of the call's evidence follows it ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let mut hidden = Vec::with_capacity(1 + evidence.len());

        hidden.push(dictionary.clone());
        hidden.extend(evidence);

        (
            Callee::Dictionary {
                class: dispatch_class,
                dictionary,
                index,
                ty: Ty::function(all, ret.as_ref().clone()),
            },
            hidden,
        )
    }

    /// Resolves a call of a member through a constraint binder ([ADR-0037]).
    ///
    /// The binder is a hidden dictionary parameter of the body, and the member is one field of
    /// it; the dictionary is the first argument of the call, as it is for a sibling read in a
    /// class body ([ADR-0040]). A member of a direct superclass is read through the superclass
    /// dictionary the binder's dictionary carries before its own methods ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn binder_callee(
        &mut self,
        binder: usize,
        member: mlkc_hir_def::MemberLoc,
        superclass: Option<u32>,
        expr: ExprId,
    ) -> (Callee, Vec<Operand>) {
        let applications = self.binder_applications();
        let Some(application) = applications.get(binder) else {
            ice!(
                "the lowering met a call of the binder #{binder}, which the declaration does not \
                 bind"
            )
        };
        let class = application.class().clone();
        let class_shape = self
            .deps
            .types(class.module)
            .and_then(|types| types.class(&class))
            .cloned()
            .unwrap_or_else(|| ice!("a class a binder names to have a shape"));
        let (dictionary_args, dispatch_class, dispatch_shape, position, dictionary) =
            match superclass {
                None => {
                    let position = class_shape
                        .methods()
                        .iter()
                        .position(|method| method.member() == &member)
                        .unwrap_or_else(|| {
                            ice!(
                                "the lowering met a call of the member `{}`, which the binder's \
                                 class does not declare",
                                member.name,
                            )
                        });

                    (
                        application.args().to_vec(),
                        class.clone(),
                        class_shape,
                        position,
                        self.assumption_operand(binder),
                    )
                },
                Some(super_index) => {
                    let Some(superclass) = class_shape.superclasses().get(super_index as usize)
                    else {
                        ice!(
                            "the lowering met a call of a superclass #{super_index}, which the \
                             class does not have"
                        )
                    };
                    let args: Vec<Ty> = superclass
                        .args()
                        .iter()
                        .map(|arg| arg.substitute(class_shape.parameters(), application.args()))
                        .collect();
                    let super_class = superclass.class().clone();
                    let super_shape = self
                        .deps
                        .types(super_class.module)
                        .and_then(|types| types.class(&super_class))
                        .cloned()
                        .unwrap_or_else(|| ice!("a superclass to have a shape"));
                    let position = super_shape
                        .methods()
                        .iter()
                        .position(|method| method.member() == &member)
                        .unwrap_or_else(|| {
                            ice!(
                                "the lowering met a call of the member `{}`, which the \
                                 superclass does not declare",
                                member.name,
                            )
                        });
                    let base = self.assumption_operand(binder);
                    let ty = Ty::Dict {
                        class: super_class.clone(),
                        args: args.clone(),
                    };
                    let span = Span::dummy();
                    let slot = self.slot(span, None, ty);

                    self.assign(
                        Place::Local(slot),
                        Rvalue::DictionaryField {
                            class: class.clone(),
                            dictionary: base,
                            index: super_index,
                        },
                        span,
                    );

                    (
                        args,
                        super_class,
                        super_shape,
                        position,
                        Operand::Local(slot),
                    )
                },
            };
        let index = dispatch_shape.superclasses().len() as u32 + position as u32;
        let Ty::Fn { params, ret } = dispatch_shape.methods()[position].ty() else {
            ice!("a class method whose type is not a function type")
        };
        let receiver = Ty::Dict {
            class: dispatch_class.clone(),
            args: dictionary_args,
        };
        let mut all = Vec::with_capacity(1 + params.len());

        all.push(receiver);
        all.extend(params.iter().cloned());

        let mut hidden = vec![dictionary.clone()];

        hidden.extend(self.evidence(expr));

        (
            Callee::Dictionary {
                class: dispatch_class,
                dictionary,
                index,
                ty: Ty::function(all, ret.as_ref().clone()),
            },
            hidden,
        )
    }

    /// The dictionary an assumption names, as the body reads it ([ADR-0037]).
    ///
    /// An assumption of an impl member may be a dictionary of the impl's context, which is the
    /// tail of the dictionary the member was called with: the class's fields come first, and the
    /// context dictionaries after them ([ADR-0040]). Every other assumption is a hidden
    /// parameter of the body.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn assumption_operand(&mut self, index: usize) -> Operand {
        let layout = self.assumption_layout();

        if let Some((base_class, offset, applications)) = &layout
            && index < applications.len()
        {
            let Some(receiver) = self.receiver else {
                ice!("the lowering met a context assumption of a body that is not a member")
            };
            let application = applications[index].clone();
            let ty = Ty::Dict {
                class: application.class().clone(),
                args: application.args().to_vec(),
            };
            let span = Span::dummy();
            let slot = self.slot(span, None, ty);

            self.assign(
                Place::Local(slot),
                Rvalue::DictionaryField {
                    class: base_class.clone(),
                    dictionary: Operand::Local(receiver),
                    index: offset.saturating_add(index) as u32,
                },
                span,
            );

            return Operand::Local(slot);
        }

        let own = index
            - layout
                .as_ref()
                .map_or(0, |(_, _, applications)| applications.len());

        match self.dictionaries.get(own) {
            Some(slot) => Operand::Local(*slot),
            None => {
                ice!(
                    "the lowering met a call of the assumption #{index}, which the body does \
                     not bind (assumptions: {}, layout: {})",
                    layout
                        .as_ref()
                        .map_or(0, |(_, _, applications)| applications.len()),
                    layout.is_some(),
                )
            },
        }
    }

    /// The dictionaries a member body reads that are not hidden parameters of the body: the
    /// class of the receiver, where the first of them stands in the dictionary, and their
    /// applications in declaration order ([ADR-0036], [ADR-0037]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn assumption_layout(
        &self,
    ) -> Option<(
        EntityLoc<mlkc_hir_def::ClassLoc>,
        usize,
        Vec<ClassApplication>,
    )> {
        let BodyLoc::Member(member) = &self.origin.item else {
            return None;
        };
        let types = self.deps.types(self.module)?;

        match &member.owner {
            MemberOwner::Impl(implementation) => {
                let shape = types.implementation(implementation)?;
                // The class of the impl's head may live in another module than the impl: an
                // impl of a class of the standard library is one, and the dictionary layout is
                // the class's, read from the module that declares it.
                let class = shape.head()?.class().clone();
                let class_shape = self.deps.types(class.module)?.class(&class)?;
                let offset = class_shape.superclasses().len() + class_shape.methods().len();

                Some((class, offset, shape.constraints().to_vec()))
            },
            MemberOwner::Class(class) => {
                let shape = types.class(class)?;

                Some((class.clone(), 0, shape.superclasses().to_vec()))
            },
        }
    }

    /// The class applications the constraints of the body bind, in declaration order.
    fn binder_applications(&self) -> Vec<ClassApplication> {
        let Some(types) = self.deps.types(self.module) else {
            return Vec::new();
        };

        match &self.origin.item {
            BodyLoc::Function(loc) => {
                types
                    .constraints(&EntityLoc {
                        module: self.module,
                        item: mlkc_hir_def::ItemLoc::Function(loc.clone()),
                    })
                    .map(<[_]>::to_vec)
                    .unwrap_or_default()
            },
            BodyLoc::Const(_) => Vec::new(),
            BodyLoc::Member(member) => types.member_assumptions(member),
        }
    }

    /// The function a member body is, and the type it crosses the ABI as.
    ///
    /// A member body is a function of the module that declares the class or the impl it belongs
    /// to; a body of another module is an import this lowering does not write yet.
    ///
    /// # Panics
    ///
    /// Panics when the member body belongs to another module.
    fn member_body(&self, member: &mlkc_hir_def::MemberLoc) -> (FunctionLoc, Ty) {
        let module = match &member.owner {
            MemberOwner::Class(class) => class.module,
            MemberOwner::Impl(implementation) => implementation.module,
        };

        let function = FunctionLoc::Entity(EntityLoc {
            module,
            item: BodyLoc::Member(member.clone()),
        });
        let ty = self
            .deps
            .types(module)
            .and_then(|types| {
                types.abi_signature_of(&BodyEntityLoc {
                    module,
                    item: BodyLoc::Member(member.clone()),
                })
            })
            .unwrap_or_else(|| ice!("a member body to have an ABI signature"));

        (function, ty)
    }

    /// The operation a call of a builtin function is, if the callee is one ([ADR-0018]).
    ///
    /// The name is resolved the way the check resolved it, and the entity is what says whether
    /// the compiler implements it: no stage matches on a name ([ADR-0010]).
    ///
    /// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    fn builtin_prim(&mut self, callee: ExprId) -> Option<PrimOp> {
        let Expr::Path(path) = self.body[callee].clone() else {
            return None;
        };
        let path = self.body[path].clone();
        let (entity, _) =
            self.walk
                .entity_of(self.module, self.resolution, &path, Namespace::Value);
        let entity = entity?;
        let function = mlkc_hir_def::FunctionLoc::try_from(entity.item).ok()?;
        let function = EntityLoc {
            module: entity.module,
            item: function,
        };

        match self.deps.builtins().functions().get(&function)? {
            // The equality is not a declared builtin: `==` over strings is a primitive of its
            // own, and the library's `Eq` uses the operator.
            BuiltinFunction::StringEq | BuiltinFunction::StringNe => None,
            BuiltinFunction::StringAppend => Some(PrimOp::StringAppend),
            BuiltinFunction::StringQuoted => Some(PrimOp::StringQuoted),
        }
    }

    /// The dictionaries a call discharges, in the order the callee declares its constraints.
    fn evidence(&mut self, expr: ExprId) -> Vec<Operand> {
        let Some(evidence) = self.checked.evidence(expr).map(<[_]>::to_vec) else {
            return Vec::new();
        };

        evidence
            .iter()
            .map(|found| self.evidence_operand(found))
            .collect()
    }

    /// One dictionary a call discharges ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn evidence_operand(&mut self, evidence: &Evidence) -> Operand {
        self.evidence_operand_in(evidence, None)
    }

    /// One dictionary a call or an impl discharges, evaluated with the assumptions its evidence
    /// refers to ([ADR-0037]).
    ///
    /// The assumptions are the body's own where they are `None`, and the dictionaries of an
    /// impl's context where the evidence of a superclass was recorded against them.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn evidence_operand_in(
        &mut self,
        evidence: &Evidence,
        assumptions: Option<&[Operand]>,
    ) -> Operand {
        match evidence {
            Evidence::Assumption(index) => {
                match assumptions {
                    Some(assumptions) => {
                        assumptions.get(*index).cloned().unwrap_or_else(|| {
                            ice!(
                                "the lowering met an assumption #{index} the context does not bind"
                            )
                        })
                    },
                    None => self.assumption_operand(*index),
                }
            },
            Evidence::Impl {
                implementation,
                goal,
                context,
                superclasses,
            } => {
                let context_dictionaries: Vec<Operand> = context
                    .iter()
                    .map(|evidence| self.evidence_operand_in(evidence, assumptions))
                    .collect();
                let superclass_dictionaries: Vec<Operand> = superclasses
                    .iter()
                    .map(|evidence| self.evidence_operand_in(evidence, Some(&context_dictionaries)))
                    .collect();

                Operand::Local(self.dictionary_of(
                    implementation,
                    goal,
                    &superclass_dictionaries,
                    &context_dictionaries,
                ))
            },
            Evidence::Project {
                evidence,
                base,
                class,
                args,
                index,
            } => {
                let dictionary = self.evidence_operand_in(evidence, assumptions);
                let span = Span::dummy();
                let ty = Ty::Dict {
                    class: class.clone(),
                    args: args.clone(),
                };
                let slot = self.slot(span, None, ty);

                self.assign(
                    Place::Local(slot),
                    Rvalue::DictionaryField {
                        class: base.clone(),
                        dictionary,
                        index: *index,
                    },
                    span,
                );

                Operand::Local(slot)
            },
            Evidence::LocalImpl(implementation) => {
                if self.member_impl == Some(*implementation)
                    && let Some(receiver) = self.receiver
                {
                    // A member of a local impl reads its own dictionary as the value the
                    // dictionary passes to it first ([ADR-0040]).
                    //
                    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
                    Operand::Local(receiver)
                } else {
                    match self.local_impl_dictionaries.get(implementation) {
                        Some(operand) => operand.clone(),
                        None => {
                            ice!(
                                "the lowering met a dictionary of the local impl \
                                 `{implementation:?}`, which the body does not declare"
                            )
                        },
                    }
                }
            },
            Evidence::Error => {
                ice!(
                    "the lowering met a call whose constraint the check could not discharge, and the \
                 body checks clean"
                )
            },
        }
    }

    /// Builds the dictionary of an impl at the application a goal solved it at ([ADR-0037]).
    ///
    /// The fields are the superclass dictionaries, then the methods in class declaration order,
    /// then the dictionaries of the impl's own context: a member body reads its context from
    /// the dictionary it is called with ([ADR-0040]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn dictionary_of(
        &mut self,
        implementation: &EntityLoc<ImplLoc>,
        goal: &ClassApplication,
        superclasses: &[Operand],
        context: &[Operand],
    ) -> LocalId {
        let span = Span::dummy();
        let class = goal.class().clone();
        let class_shape = self
            .deps
            .types(class.module)
            .and_then(|types| types.class(&class))
            .unwrap_or_else(|| ice!("a class a goal solved to have a shape"));
        let mut fields =
            Vec::with_capacity(superclasses.len() + class_shape.methods().len() + context.len());

        fields.extend(superclasses.iter().cloned());

        for method in class_shape.methods() {
            let member = self
                .deps
                .types(implementation.module)
                .and_then(|types| {
                    types
                        .members()
                        .find(|(loc, _)| {
                            loc.name == method.member().name
                                && matches!(&loc.owner, MemberOwner::Impl(entity) if entity == implementation)
                        })
                        .map(|(loc, _)| loc.clone())
                })
                .unwrap_or_else(|| method.member().clone());
            let (function, ty) = self.member_body(&member);
            let slot = self.slot(span, None, ty);

            self.assign(Place::Local(slot), Rvalue::Function { function }, span);
            fields.push(Operand::Local(slot));
        }

        fields.extend(context.iter().cloned());

        let ty = Ty::Dict {
            class: class.clone(),
            args: goal.args().to_vec(),
        };
        let slot = self.slot(span, None, ty);

        self.assign(
            Place::Local(slot),
            Rvalue::Dictionary { class, fields },
            span,
        );

        slot
    }

    /// Builds the dictionary of an impl declared in a `local` block ([ADR-0036]).
    ///
    /// The fields are the superclass dictionaries, then the methods in class declaration
    /// order, then the dictionaries of the impl's context, as they are for a module impl; the
    /// value is built once, where the impl is declared, and every use passes it.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn local_dictionary(&mut self, implementation: LocalImplId) -> Operand {
        let span = Span::dummy();
        let checked = self
            .checked
            .local_impl(implementation)
            .cloned()
            .unwrap_or_else(|| ice!("a local impl the check recorded no shape for"));
        let class = checked.head().class().clone();
        let class_shape = self
            .deps
            .types(class.module)
            .and_then(|types| types.class(&class))
            .cloned()
            .unwrap_or_else(|| ice!("a class a local impl is for to have a shape"));
        let context: Vec<Operand> = checked
            .context()
            .iter()
            .map(|evidence| self.evidence_operand_in(evidence, None))
            .collect();
        let superclasses: Vec<Operand> = checked
            .superclasses()
            .iter()
            .map(|evidence| self.evidence_operand_in(evidence, Some(&context)))
            .collect();
        let provided: Vec<Option<LocalMemberId>> = class_shape
            .methods()
            .iter()
            .map(|method| {
                self.body[implementation]
                    .members
                    .iter()
                    .find(|member| member.name == method.member().name)
                    .map(|member| LocalMemberId::new(implementation, member.index))
            })
            .collect();
        let mut fields =
            Vec::with_capacity(superclasses.len() + class_shape.methods().len() + context.len());

        fields.extend(superclasses);

        for (position, method) in class_shape.methods().iter().enumerate() {
            let (function, ty) = match provided[position] {
                Some(id) => {
                    let ty = {
                        let checked_member = checked
                            .member(id)
                            .unwrap_or_else(|| ice!("a member a local impl declares"));

                        local_member_abi(&checked, checked_member)
                    };
                    let function = FunctionLoc::Lifted {
                        origin: self.origin.clone(),
                        id: LiftedId::LocalImplMember(id),
                    };

                    (function, ty)
                },
                None => self.member_body(method.member()),
            };
            let slot = self.slot(span, None, ty);

            self.assign(Place::Local(slot), Rvalue::Function { function }, span);
            fields.push(Operand::Local(slot));
        }

        fields.extend(context);

        let ty = Ty::Dict {
            class: class.clone(),
            args: checked.parameters().to_vec(),
        };
        let slot = self.slot(span, None, ty);

        self.assign(
            Place::Local(slot),
            Rvalue::Dictionary { class, fields },
            span,
        );

        Operand::Local(slot)
    }

    /// Lowers a binary operation into a primitive.
    fn binary(&mut self, lhs: ExprId, op: BinaryOp, rhs: ExprId) -> Rvalue {
        let left = self.expr(lhs);
        let right = self.expr(rhs);
        let args = vec![Operand::Local(left), Operand::Local(right)];

        let (Some(lhs_ty), Some(rhs_ty)) = (
            self.checked.expr_type(lhs).cloned(),
            self.checked.expr_type(rhs).cloned(),
        ) else {
            ice!("the lowering met `{op}` on operands the check left no type for")
        };

        Rvalue::Prim {
            op: self.binary_prim(op, &lhs_ty, &rhs_ty),
            args,
        }
    }

    /// The primitive of a binary operator.
    ///
    /// Every operator of the language is a rule of the check for now, and the rule is what
    /// picks the primitive: a pair of operands the check accepted has one, and a pair without
    /// one is a gap of the check.
    fn binary_prim(&mut self, op: BinaryOp, lhs: &Ty, rhs: &Ty) -> PrimOp {
        let int = self.deps.builtins().int().clone();
        let boolean = self.deps.builtins().boolean().clone();
        let string = self.deps.builtins().string().clone();
        let ints = is_adt(lhs, &int) && is_adt(rhs, &int);
        let booleans = is_adt(lhs, &boolean) && is_adt(rhs, &boolean);
        let strings = is_adt(lhs, &string) && is_adt(rhs, &string);

        match op {
            BinaryOp::Add if ints => PrimOp::IntAdd,
            BinaryOp::Sub if ints => PrimOp::IntSub,
            BinaryOp::Mul if ints => PrimOp::IntMul,
            BinaryOp::Div if ints => PrimOp::IntDiv,
            BinaryOp::Lt if ints => PrimOp::IntLt,
            BinaryOp::Le if ints => PrimOp::IntLe,
            BinaryOp::Gt if ints => PrimOp::IntGt,
            BinaryOp::Ge if ints => PrimOp::IntGe,
            BinaryOp::Eq if ints => PrimOp::IntEq,
            BinaryOp::Ne if ints => PrimOp::IntNe,
            BinaryOp::Eq if booleans => PrimOp::BoolEq,
            BinaryOp::Ne if booleans => PrimOp::BoolNe,
            BinaryOp::Eq if strings => PrimOp::StringEq,
            BinaryOp::Ne if strings => PrimOp::StringNe,
            BinaryOp::And if booleans => PrimOp::BoolAnd,
            BinaryOp::Or if booleans => PrimOp::BoolOr,
            op => {
                ice!(
                    "the lowering met `{op}` on `{lhs}` and `{rhs}`, and the language has no \
                 primitive for it",
                )
            },
        }
    }

    /// Lowers a unary operation.
    fn unary(&mut self, op: UnaryOp, operand: ExprId) -> Rvalue {
        let value = self.expr(operand);

        match op {
            // A sign that keeps the value is the value.
            UnaryOp::Pos => Rvalue::Use(Operand::Local(value)),
            UnaryOp::Neg => {
                let ty = self.checked.expr_type(operand).cloned();

                match ty {
                    Some(ty) if is_adt(&ty, self.deps.builtins().int()) => {
                        Rvalue::Prim {
                            op: PrimOp::IntNeg,
                            args: vec![Operand::Local(value)],
                        }
                    },
                    Some(ty) => {
                        ice!(
                            "the lowering met `{op}` on `{ty}`, and the language has no primitive \
                         for it",
                        )
                    },
                    None => {
                        ice!(
                            "the lowering met `{op}` on an operand the check left no type \
                                  for"
                        )
                    },
                }
            },
        }
    }

    /// The resolved shape of a data type, where the lowering was given the surface of its
    /// module or the check of the body that declares it.
    fn data(&self, adt: &AdtRef) -> Option<DataTypes> {
        match adt {
            AdtRef::Module(adt) => self.deps.types(adt.module)?.data(adt).cloned(),
            AdtRef::Local(id) => self.checked.local_data(*id).cloned(),
        }
    }

    /// Allocates a slot.
    fn slot(&mut self, span: Span, name: Option<Name>, ty: Ty) -> LocalId {
        self.builder.local(LocalData { span, name, ty })
    }

    /// Opens a block: a placeholder the walk fills when control reaches its end.
    fn open(&mut self) -> BlockId {
        open_block(&mut self.builder)
    }

    /// Fills the current block, and gives it the terminator control goes on with.
    ///
    /// The statements collected so far are the statements of the block, and the walk goes on in
    /// whatever block the caller makes current next.
    fn seal(&mut self, term: Terminator) {
        let stmts = std::mem::take(&mut self.stmts);

        *self.builder.block_mut(self.current) = Block {
            params: Vec::new(),
            stmts,
            term,
        };
    }

    /// Writes one assignment into the current block.
    fn assign(&mut self, place: Place, rvalue: Rvalue, span: Span) {
        self.stmts.push(Stmt {
            kind: StmtKind::Assign { place, rvalue },
            span,
        });
    }

    /// Where an expression is written.
    fn span_expr(&self, expr: ExprId) -> Span {
        self.source_map
            .expr(expr)
            .map_or_else(Span::dummy, |range| Span::new(self.module.0, range))
    }

    /// Where a pattern is written.
    fn span_pat(&self, pat: PatId) -> Span {
        self.source_map
            .pat(pat)
            .map_or_else(Span::dummy, |range| Span::new(self.module.0, range))
    }
}

/// Whether a type is a data type that takes no arguments, and that data type.
fn is_adt(ty: &Ty, adt: &EntityLoc<AdtLoc>) -> bool {
    matches!(ty, Ty::Adt { adt: found, args } if args.is_empty() && found.is(adt))
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use mlkc_diagnostics::Ice;
    use mlkc_hir_def::{
        AdtLoc, BodyEntityLoc, EntityLoc, ItemLocLike, ItemTree, ModuleId, ModuleScope, Name,
        Prelude, ProjectGraph, Resolution,
    };
    use mlkc_hir_ty::{Builtins, CheckDeps};
    use mlkc_lower::{LoweredBody, lower_body as lower_hir, lower_module};
    use mlkc_mir::{CodeRef, LambdaId};
    use mlkc_parser::parse;
    use mlkc_resolve::closure;
    use mlkc_syntax::ModuleRoot;
    use mlkc_typeck::{check_body, resolve_module_types};
    use mlkc_vfs::{FileId, RelPathBuf};

    use super::{Bodies, Callee, FunctionLoc, LiftedId, MirBody, Rvalue, StmtKind, lower_body};
    use crate::construct_ssa;

    /// The data types of the language, as a module of a test declares them.
    const BUILTINS: &str = "#[builtin]\ndata Int\n\n#[builtin]\ndata Unit\n\n#[builtin]\ndata String\n\n#[builtin]\ndata Bool\n";

    /// A module of a test: its surface, its bodies, and what the check and the lowering read.
    struct Fixture {
        tree: ItemTree,
        resolution: Resolution,
        deps: CheckDeps,
        bodies: Vec<(BodyEntityLoc, LoweredBody)>,
    }

    /// The module of `source`, lowered, resolved, and checked as far as a surface goes.
    fn fixture(source: &str) -> Fixture {
        let module = ModuleId(FileId::from_raw(0));
        let parsed = parse(source);
        let root = parsed.tree::<ModuleRoot>();
        let relative = RelPathBuf::try_from("main.mlk").expect("a relative path");
        let lowered = lower_module(module, &root, &Prelude::none(), &[], relative.as_path());

        let tree = lowered.item_tree;
        let builtins = Builtins::new(
            adt(&tree, "Int"),
            adt(&tree, "Unit"),
            adt(&tree, "String"),
            adt(&tree, "Bool"),
        );
        let resolution = Resolution::new(Arc::new(ModuleScope::default()), BTreeMap::new());
        let graph = Arc::new(ProjectGraph::default());
        let closure = closure::of(module, &tree, &graph, &BTreeMap::new(), &mut |_| None);
        let deps = CheckDeps::new(builtins)
            .with_graph(graph)
            .with_closure(closure);

        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(module, Arc::new(types));

        let bodies = lowered
            .bodies
            .iter()
            .filter_map(|decl| {
                lower_hir(&tree, &decl.decl, &[]).map(|body| (decl.owner.clone(), body))
            })
            .collect();

        Fixture {
            tree,
            resolution,
            deps,
            bodies,
        }
    }

    /// The data type of a module under a name.
    fn adt(tree: &ItemTree, name: &str) -> EntityLoc<AdtLoc> {
        let (item, _) = tree
            .entities()
            .find(|(item, _)| item.name() == Some(&Name::new(name)))
            .expect("the data type to be declared");

        EntityLoc {
            module: tree.module(),
            item: AdtLoc::try_from(item).expect("a data type"),
        }
    }

    /// Checks the first body of `source`, lowers it, and answers the MIR and the SSA form of it:
    /// the body of the entity and every function lifted out of it, flat.
    fn lower(source: &str) -> (Bodies, Bodies) {
        let fixture = fixture(source);
        let (owner, body) = fixture.bodies.first().expect("a body of the fixture");
        let (checked, diagnostics) = check_body(
            owner.clone(),
            &fixture.tree,
            &body.body,
            &fixture.resolution,
            &fixture.deps,
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let mir = lower_body(
            owner.clone(),
            &fixture.tree,
            &body.body,
            &body.source_map,
            &checked,
            &fixture.resolution,
            &fixture.deps,
        );
        let ssa = construct_ssa(&mir);

        (mir, ssa)
    }

    #[test]
    fn a_lambda_lifts_its_code_and_captures_what_it_reads() {
        let source = format!(
            "{BUILTINS}fun main(): Int = \
             let base = 40 in \
             let add = fn(x: Int) => x + base in \
             add(2)\n"
        );
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(mir.len(), 2, "the body of the entity and its lambda");

        // The lambda is a function of its own, with the type the checker gave it and what its
        // body reads of the enclosing body; the read inside the lifted code is a `Capture`,
        // bound to a slot of the lambda's own.
        let lambda = mir
            .bodies
            .iter()
            .find(|body| body.is_lambda())
            .expect("the lifted lambda");
        let id = lambda.function.lambda().expect("the id of a lambda");

        assert_eq!(lambda.ty.to_string(), "(Int) -> Int");
        assert_eq!(lambda.captures.len(), 1);
        assert_eq!(lambda.captures[0].name, Some(Name::new("base")));
        assert_eq!(
            lambda
                .blocks
                .iter()
                .flat_map(|(_, block)| block.stmts.iter())
                .filter(|stmt| {
                    matches!(stmt.kind, StmtKind::Assign {
                        rvalue: Rvalue::Capture { .. },
                        ..
                    })
                })
                .count(),
            1,
        );

        // The enclosing body creates the closure over the slot the captured binding holds.
        let created = mir
            .root()
            .blocks
            .iter()
            .flat_map(|(_, block)| block.stmts.iter())
            .find_map(|stmt| {
                match &stmt.kind {
                    StmtKind::Assign {
                        rvalue:
                            Rvalue::Closure {
                                lambda: created,
                                captures,
                            },
                        ..
                    } => Some((*created, captures.len())),
                    _ => None,
                }
            })
            .expect("the body to create a closure");

        assert_eq!(created, (id, 1));

        // The SSA form of the lambda is built with the body's, and its captures are values of
        // its own frame, so it holds no slot.
        assert_eq!(ssa.root().validate_ssa(), Ok(()));

        let lambda = ssa
            .bodies
            .iter()
            .find(|body| body.is_lambda())
            .expect("the lifted lambda");

        assert!(
            lambda.locals.is_empty(),
            "the SSA form of a lambda has no slots"
        );
    }

    #[test]
    fn a_nested_lambda_is_a_function_of_the_body_that_wrote_it() {
        let source = format!(
            "{BUILTINS}fun main(): Int = \
             let base = 40 in \
             let add = fn(x: Int) => fn(y: Int) => x + y + base in \
             add(1)(1)\n"
        );
        let (mir, _) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(mir.len(), 3, "the body of the entity and two lambdas");

        // Every lambda is a body of its own: the outer one captures the `let`, and the inner
        // one captures the outer lambda's parameter and its capture.
        let outer = mir
            .bodies
            .iter()
            .find(|body| body.captures.len() == 1)
            .expect("the outer lambda");
        let inner = mir
            .bodies
            .iter()
            .find(|body| body.captures.len() == 2)
            .expect("the inner lambda");
        let outer_id = outer.function.lambda().expect("the outer lambda's id");
        let inner_id = inner.function.lambda().expect("the inner lambda's id");

        assert_eq!(outer.captures[0].name, Some(Name::new("base")));
        assert_eq!(inner.captures[0].name, Some(Name::new("x")));
        assert_eq!(inner.captures[1].name, Some(Name::new("base")));

        // The body creates the outer lambda, and the outer lambda's code creates the inner one.
        let created = |code: CodeRef<'_>| -> Vec<LambdaId> {
            code.blocks
                .iter()
                .flat_map(|(_, block)| block.stmts.iter())
                .filter_map(|stmt| {
                    match &stmt.kind {
                        StmtKind::Assign {
                            rvalue: Rvalue::Closure { lambda, .. },
                            ..
                        } => Some(*lambda),
                        _ => None,
                    }
                })
                .collect()
        };

        assert_eq!(created(mir.root().code()), [outer_id]);
        assert_eq!(created(by_lambda(&mir, outer_id).code()), [inner_id]);
        assert_eq!(created(by_lambda(&mir, inner_id).code()), []);
    }

    #[test]
    fn an_if_may_be_written_in_a_condition() {
        let source = format!(
            "{BUILTINS}fun pick(a: Bool, b: Bool, c: Bool): Int = \
             if (if a then b else c) then 1 else 2\n"
        );
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));

        // The condition is a choice of its own: the walk of the condition leaves control in the
        // block the arms of it meet in, and the branch that reads it is written there --- the
        // block of the outer condition is the join of the inner one.
        assert_eq!(
            dump_of(&mir),
            "fun pick (entry b0)\n  params: v0: Bool, v1: Bool, v2: Bool\n  b0:\n    l0(a) = use v0\n    l1(b) = use v1\n    l2(c) = use v2\n    l5 = use l0\n    branch l5 -> b4, b5\n  b1:\n    l8 = const 1\n    l3 = use l8\n    goto b3\n  b2:\n    l9 = const 2\n    l3 = use l9\n    goto b3\n  b3:\n    return l3\n  b4:\n    l6 = use l1\n    l4 = use l6\n    goto b6\n  b5:\n    l7 = use l2\n    l4 = use l7\n    goto b6\n  b6:\n    branch l4 -> b1, b2\n",
        );

        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun pick (entry b0)\n  params: v0: Bool, v1: Bool, v2: Bool\n  b0:\n    branch v0 -> b4, b5\n  b1:\n    v5 = const 1\n    goto b3(v5)\n  b2:\n    v4 = const 2\n    goto b3(v4)\n  b3(v6):\n    return v6\n  b4:\n    goto b6(v1)\n  b5:\n    goto b6(v2)\n  b6(v3):\n    branch v3 -> b1, b2\n",
        );
    }

    #[test]
    fn an_if_without_an_else_selects_the_unit_it_is() {
        let source = format!("{BUILTINS}fun log(flag: Bool): Unit = if flag then log(flag)\n");
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));

        // The block control falls into when no condition holds writes the unit the expression
        // is, so that what is written after the `if` reads one slot however many arms the
        // choice has. The block is written like any other arm of the choice.
        assert_eq!(
            dump_of(&mir),
            "fun log (entry b0)\n  params: v0: Bool\n  b0:\n    l0(flag) = use v0\n    l2 = use l0\n    branch l2 -> b1, b2\n  b1:\n    l4 = use l0\n    l3 = call fun log(l4)\n    l1 = use l3\n    goto b3\n  b2:\n    l1 = const unit\n    goto b3\n  b3:\n    return l1\n",
        );

        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun log (entry b0)\n  params: v0: Bool\n  b0:\n    branch v0 -> b1, b2\n  b1:\n    v2 = call fun log(v0)\n    goto b3(v2)\n  b2:\n    v1 = const unit\n    goto b3(v1)\n  b3(v3):\n    return v3\n",
        );
    }

    #[test]
    fn an_if_branches_and_writes_its_slot() {
        let source = format!("{BUILTINS}fun pick(flag: Bool): Int = if flag then 1 else 2\n");
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));

        // The condition is evaluated in the entry block, which branches; every arm writes the
        // slot of the `if` and goes to the block the arms meet in, and what is written after
        // the `if` is written there.
        assert_eq!(
            dump_of(&mir),
            "fun pick (entry b0)\n  params: v0: Bool\n  b0:\n    l0(flag) = use v0\n    l2 = use l0\n    branch l2 -> b1, b2\n  b1:\n    l3 = const 1\n    l1 = use l3\n    goto b3\n  b2:\n    l4 = const 2\n    l1 = use l4\n    goto b3\n  b3:\n    return l1\n",
        );

        // The value the arms agree on is born at the join: the SSA form gives it a parameter of
        // the block the arms meet in, and each arm passes its own value.
        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun pick (entry b0)\n  params: v0: Bool\n  b0:\n    branch v0 -> b1, b2\n  b1:\n    v2 = const 1\n    goto b3(v2)\n  b2:\n    v1 = const 2\n    goto b3(v1)\n  b3(v3):\n    return v3\n",
        );
    }

    #[test]
    fn an_elif_chain_is_a_chain_of_branches_that_meet_at_one_block() {
        let source = format!(
            "{BUILTINS}fun pick(low: Bool, high: Bool): Int = \
             if low then 1 elif high then 2 else 3\n"
        );
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));

        // The `elif` is a condition of its own: the arm before it fails into the block that
        // evaluates it, and the block branches to the arm the condition selects and to the
        // expression selected when nothing holds.
        assert_eq!(
            dump_of(&mir),
            "fun pick (entry b0)\n  params: v0: Bool, v1: Bool\n  b0:\n    l0(low) = use v0\n    l1(high) = use v1\n    l3 = use l0\n    branch l3 -> b1, b2\n  b1:\n    l5 = const 1\n    l2 = use l5\n    goto b5\n  b2:\n    l4 = use l1\n    branch l4 -> b3, b4\n  b3:\n    l6 = const 2\n    l2 = use l6\n    goto b5\n  b4:\n    l7 = const 3\n    l2 = use l7\n    goto b5\n  b5:\n    return l2\n",
        );

        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun pick (entry b0)\n  params: v0: Bool, v1: Bool\n  b0:\n    branch v0 -> b1, b2\n  b1:\n    v4 = const 1\n    goto b5(v4)\n  b2:\n    branch v1 -> b3, b4\n  b3:\n    v3 = const 2\n    goto b5(v3)\n  b4:\n    v2 = const 3\n    goto b5(v2)\n  b5(v5):\n    return v5\n",
        );
    }

    #[test]
    fn an_if_may_be_read_where_a_value_belongs() {
        let source = format!("{BUILTINS}fun pick(flag: Bool): Int = (if flag then 1 else 2) + 3\n");
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));

        // What is written after the `if` is written in the block the arms meet in: the sum is
        // computed there, over the slot the arms wrote.
        assert_eq!(
            dump_of(&mir),
            "fun pick (entry b0)\n  params: v0: Bool\n  b0:\n    l0(flag) = use v0\n    l3 = use l0\n    branch l3 -> b1, b2\n  b1:\n    l4 = const 1\n    l2 = use l4\n    goto b3\n  b2:\n    l5 = const 2\n    l2 = use l5\n    goto b3\n  b3:\n    l6 = const 3\n    l1 = prim int-add(l2, l6)\n    return l1\n",
        );

        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun pick (entry b0)\n  params: v0: Bool\n  b0:\n    branch v0 -> b1, b2\n  b1:\n    v2 = const 1\n    goto b3(v2)\n  b2:\n    v1 = const 2\n    goto b3(v1)\n  b3(v4):\n    v3 = const 3\n    v5 = prim int-add(v4, v3)\n    return v5\n",
        );
    }

    #[test]
    fn an_if_may_be_written_inside_an_arm() {
        let source = format!(
            "{BUILTINS}fun pick(flag: Bool): Int =\n    if flag then\n        let x = 1 in\n        x\n    else\n        if flag then 2 else 3\n"
        );
        let (mir, ssa) = lower(&source);

        // The arm holds a `let` and an `if` of its own: what the arm writes is written where
        // the walk of the arm ended, and the join of the arm's own `if` that is.
        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(ssa.root().validate_ssa(), Ok(()));

        assert_eq!(
            dump_of(&ssa),
            "fun pick (entry b0)\n  params: v0: Bool\n  b0:\n    branch v0 -> b1, b2\n  b1:\n    v4 = const 1\n    goto b3(v4)\n  b2:\n    branch v0 -> b4, b5\n  b3(v5):\n    return v5\n  b4:\n    v2 = const 2\n    goto b6(v2)\n  b5:\n    v1 = const 3\n    goto b6(v1)\n  b6(v3):\n    goto b3(v3)\n",
        );
    }

    #[test]
    fn a_truth_value_lowers_into_a_constant() {
        let source = format!("{BUILTINS}fun both(): Bool = true && false\n");
        let (mir, ssa) = lower(&source);

        // A truth value is a word like any other: it lowers into the constant it is, and the
        // operator over two of them is the word-level one.
        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(
            dump_of(&mir),
            "fun both (entry b0)\n  b0:\n    l1 = const true\n    l2 = const false\n    l0 = prim bool-and(l1, l2)\n    return l0\n",
        );

        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun both (entry b0)\n  b0:\n    v0 = const true\n    v1 = const false\n    v2 = prim bool-and(v0, v1)\n    return v2\n",
        );
    }

    #[test]
    fn a_body_of_one_expression_lowers_into_slots() {
        let source = format!("{BUILTINS}fun double(value: Int): Int = value + value\n");
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(
            dump_of(&mir),
            "fun double (entry b0)\n  params: v0: Int\n  b0:\n    l0(value) = use v0\n    l2 = use l0\n    l3 = use l0\n    l1 = prim int-add(l2, l3)\n    return l1\n",
        );

        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            dump_of(&ssa),
            "fun double (entry b0)\n  params: v0: Int\n  b0:\n    v1 = prim int-add(v0, v0)\n    return v1\n",
        );
    }

    #[test]
    fn a_let_binds_a_slot_for_the_scope_of_its_body() {
        let source = format!("{BUILTINS}fun identity(value: Int): Int = let x = value in x\n");
        let (mir, _) = lower(&source);

        assert_eq!(
            dump_of(&mir),
            "fun identity (entry b0)\n  params: v0: Int\n  b0:\n    l0(value) = use v0\n    l2 = use l0\n    l3(x) = use l2\n    l4 = use l3\n    l1 = use l4\n    return l1\n",
        );
    }

    #[test]
    fn a_function_declared_inside_a_body_is_a_body_of_its_own() {
        let source = format!(
            "{BUILTINS}fun main(value: Int): Int = local fun double(x: Int): Int = x * 2 in \
             double(value)\n"
        );
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(ssa.root().validate_ssa(), Ok(()));
        assert_eq!(
            mir.len(),
            2,
            "the body of the entity and the function it declares"
        );

        let local = mir
            .bodies
            .iter()
            .find(|body| body.name == Some(Name::new("double")))
            .expect("the function declared in a `local`");

        assert_eq!(local.ty.to_string(), "(Int) -> Int");
        assert_eq!(local.param_names, [Some(Name::new("x"))]);
        assert_eq!(local.params.len(), 1);

        // The call of the function is a direct call of the lifted function, and its code is the
        // body the list holds.
        assert!(
            mir.root()
                .blocks
                .iter()
                .flat_map(|(_, block)| block.stmts.iter())
                .any(|stmt| {
                    matches!(&stmt.kind, StmtKind::Assign {
                        rvalue: Rvalue::Call {
                            callee: Callee::Direct(FunctionLoc::Lifted {
                                id: LiftedId::Local(_),
                                ..
                            }),
                            ..
                        },
                        ..
                    })
                }),
        );

        // The dump reads the function under the header of a function of its own, named under
        // the entity that declared it.
        assert!(
            dump_of_body(local).contains("fun main::double (entry b0)"),
            "{}",
            dump_of_body(local),
        );
    }

    #[test]
    fn a_function_declared_inside_a_body_may_call_itself() {
        let source = format!(
            "{BUILTINS}fun main(value: Int): Int = local fun down(x: Int): Int = \
             if x == 0 then 0 else down(x - 1) in down(value)\n"
        );
        let (mir, ssa) = lower(&source);

        assert_eq!(mir.root().validate_cfg(), Ok(()));
        assert_eq!(ssa.root().validate_ssa(), Ok(()));

        // The recursive call inside the function names the function itself.
        let local = mir
            .bodies
            .iter()
            .find(|body| body.name == Some(Name::new("down")))
            .expect("the function declared in a `local`");
        let calls = local
            .blocks
            .iter()
            .flat_map(|(_, block)| block.stmts.iter())
            .filter(|stmt| {
                matches!(&stmt.kind, StmtKind::Assign {
                    rvalue: Rvalue::Call {
                        callee: Callee::Direct(FunctionLoc::Lifted {
                            id: LiftedId::Local(_),
                            ..
                        }),
                        ..
                    },
                    ..
                })
            })
            .count();

        assert_eq!(calls, 1);
    }

    #[test]
    fn a_lambda_written_in_a_function_declared_inside_a_body_is_a_body_of_the_owner() {
        let source = format!(
            "{BUILTINS}fun main(): Int = local fun apply(): Int = (fn(x: Int) => x)(1) in apply()\n"
        );
        let (mir, ssa) = lower(&source);

        // The lambda is a body of the HIR body, whichever function of it wrote the expression,
        // and the SSA form builds it like every other body.
        let lambda = mir
            .bodies
            .iter()
            .find(|body| body.is_lambda())
            .expect("the lifted lambda");

        assert_eq!(lambda.origin(), mir.root().origin());
        assert_eq!(mir.len(), 3, "the body, a function, and a lambda");
        assert_eq!(ssa.len(), 3);
    }

    #[test]
    fn a_body_the_check_rejected_is_a_bug_and_not_a_diagnostic() {
        let source = format!("{BUILTINS}fun big(): Int = 1099511627776\n");
        let fixture = fixture(&source);
        let (owner, body) = fixture.bodies.first().expect("a body of the fixture");
        let (checked, diagnostics) = check_body(
            owner.clone(),
            &fixture.tree,
            &body.body,
            &fixture.resolution,
            &fixture.deps,
        );
        assert_eq!(diagnostics.len(), 1, "the check reports the literal");

        // The driver is what keeps a body the check rejected away from the lowering; a caller
        // that hands one over breaks the contract, and the pass says so with an internal compiler
        // exception a host can read --- never with a diagnostic of its own.
        let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lower_body(
                owner.clone(),
                &fixture.tree,
                &body.body,
                &body.source_map,
                &checked,
                &fixture.resolution,
                &fixture.deps,
            )
        }))
        .expect_err("the lowering to be an exception");

        let ice = payload
            .downcast_ref::<Ice>()
            .expect("the payload to be an exception");

        assert!(ice.message().contains("1099511627776"), "{ice}");
    }

    /// The dump of the body of the entity, which the tests read the lowering and the SSA form by.
    fn dump_of(bodies: &Bodies) -> String {
        mlkc_mir::dump::body(bodies.root())
    }

    /// The dump of one lifted body.
    fn dump_of_body(body: &MirBody) -> String {
        mlkc_mir::dump::body(body)
    }

    /// The body of a lambda, by its id.
    fn by_lambda(bodies: &Bodies, id: LambdaId) -> &MirBody {
        bodies
            .bodies
            .iter()
            .find(|body| body.function.lambda() == Some(id))
            .map(Arc::as_ref)
            .expect("the body of the lambda")
    }
}
