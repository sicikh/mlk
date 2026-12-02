//! The check of one body: bidirectional Hindley–Milner, one body at a time.
//!
//! `infer` computes the type of an expression nothing fixes the type of; `check` verifies an
//! expression where something does. Both record what they found, and nothing of the engine
//! reaches storage: a variable is resolved, generalized into a parameter, or reported
//! ([ADR-0017]).
//!
//! A body reads the surface of its own module --- its own signature, and the signatures of the
//! functions it calls --- and the surfaces of the modules its paths name, which the driver
//! assembles into a [`CheckDeps`] together with the closure of the check and the data types of the
//! language. A path that names a module, a module of a project above all, is walked over that
//! closure ([ADR-0016]); the data types of the language are handed in as
//! [`Builtins`](mlkc_hir_ty::Builtins), and the check knows no primitive:
//! `Int` and `String` are data types like any other.
//!
//! [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
//! [ADR-0017]: ../../docs/adr/0017-resolved-types.md

use mlkc_hir_def::{
    AdtRef, AssocLoc, BinaryOp, Body, BodyEntityLoc, BodyLoc, ClassLoc, ConstructorLoc,
    DictionaryEntryData, EntityLoc, Expr, ExprId, IfArm, ImplLoc, ItemKind, ItemLoc, ItemLocLike,
    ItemTree, Kind, LambdaParam, Literal, LocalAdtId, LocalDefId, LocalFunctionId, LocalImplId,
    LocalMemberId, MatchArm, MemberLoc, MemberOwner, Name, Namespace, Pat, PatArg, PatId,
    PathAnchor, PathData, PathId, PatternMember, Resolution, SelectorLoc, TypeRef, TypeVarId,
    TypeVarOwner, UnaryOp, ValueMember,
};
use mlkc_hir_ty::{
    CheckDeps, CheckedBody, ClassApplication, ConstraintEquation, DataTypes, DictionaryMethod,
    Evidence, GoalRecord, GoalSource, INT_MAX, INT_MIN, Ty,
};
use mlkc_stdx::FxIndexMap;
use rustc_hash::FxHashMap;

use crate::{
    diagnostic::{TypeDiag, TypeError, TypePlace},
    engine::{Engine, InferTy, Scheme, UnifyError},
    resolve::PathResolver,
};

/// Checks one body against the signatures its module wrote.
///
/// `owner` is the entity the body belongs to, and its signature is read from the surface of the
/// module the check is given in `deps`. The body's own module's surface must be there: the types
/// of a module are resolved before its bodies are checked, and a missing surface is reported as
/// [`TypeError::MissingSignature`]. `resolution` is what the names of the module denote, and what
/// each of its imports resolved to.
pub fn check_body(
    owner: BodyEntityLoc,
    tree: &ItemTree,
    body: &Body,
    resolution: &Resolution,
    deps: &CheckDeps,
) -> (CheckedBody, Vec<TypeDiag>) {
    let module = owner.module();
    let info_owner = owner.clone();
    // The associated-type equations the declaration ascribes are what a projection means inside
    // its body ([ADR-0036]).
    //
    // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    let givens: Vec<ConstraintEquation> = deps
        .types(module)
        .map(|types| types.equations_of(&info_owner).to_vec())
        .unwrap_or_default();
    let mut checker = Checker {
        engine: Engine::new(owner.var_owner()),
        owner,
        tree,
        body,
        resolver: PathResolver::new(module, tree, resolution, deps),
        deps,
        bindings: FxHashMap::default(),
        local_types: FxIndexMap::default(),
        expr_types: FxIndexMap::default(),
        pat_types: FxIndexMap::default(),
        value_members: FxIndexMap::default(),
        pattern_members: FxIndexMap::default(),
        instantiations: FxHashMap::default(),
        evidence: FxIndexMap::default(),
        dictionary_methods: FxIndexMap::default(),
        goal_records: Vec::new(),
        local_impls: Vec::new(),
        local_impls_checked: FxIndexMap::default(),
        local_assumptions: Vec::new(),
        local_impl_self: None,
        class_members: class_members(deps, &info_owner, &givens),
        binder_names: binder_names(tree, &info_owner),
        givens,
        deferred: Vec::new(),
        split_reported: Vec::new(),
        diagnostics: Vec::new(),
    };
    checker.run();

    checker.finish()
}

/// Which position an expression is read in.
///
/// The name of a function is not a value the language has: what a call calls is a name, and
/// a lambda is how a value of a function is written. A name read anywhere else denotes no
/// value ([ADR-0018]).
///
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    /// Where a value belongs.
    Value,
    /// The callee of a call.
    Callee,
}

/// What a builtin expression needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Builtin {
    /// `Int`: the type of an integer literal and of an arithmetic operator.
    Int,
    /// `String`: the type of a string literal.
    String,
    /// `Bool`: the type of a comparison and of a logical operator.
    Boolean,
    /// `Unit`: the type of a choice that selects no value, and of a body that gives none.
    Unit,
}

/// What a use of an entity instantiated: the parameters it replaced, and what it replaced them
/// with, which is what the entity's constraints are instantiated with too.
#[derive(Debug, Clone)]
struct Instantiation {
    /// The entity whose signature the use instantiated.
    entity: EntityLoc,
    /// The parameters of the entity the signature held.
    params: Vec<TypeVarId>,
    /// The variables the parameters were replaced with.
    fresh: Vec<crate::engine::InferTy>,
}

/// One list of dictionaries written at one place ([ADR-0037]).
///
/// A call writes its list, and an entry of it may write a list of its own. The lists of one
/// call are one arena: an entry is addressed by the list it is written in and its place in it,
/// and the goals of its context are discharged in its own braces first and in the enclosing
/// lists after them.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Default)]
struct DictionaryLists {
    /// The lists, the list of the call first.
    lists: Vec<DictionaryList>,
    /// The entries whose context is being resolved, and the application each was chosen at:
    /// an entry its own context needs is an unguarded cycle ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    visiting: Vec<(usize, usize, ClassApplication)>,
}

/// One list of dictionary entries ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug)]
struct DictionaryList {
    /// The entries, in the order they are written.
    entries: Vec<DictionaryEntry>,
    /// The list this one is written in, whose givens a goal falls through to.
    parent: Option<usize>,
}

/// One dictionary entry of a list ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug)]
struct DictionaryEntry {
    /// The binder the entry fills, where the entry is written as `name = entry`.
    binder: Option<Name>,
    /// The name of the impl or of the constraint binder the entry supplies.
    name: Name,
    /// The type arguments the entry writes.
    type_args: Vec<TypeRef>,
    /// The list the entry's own braces hold, where it writes some.
    nested: Option<usize>,
    /// Whether a goal used the entry.
    used: bool,
}

/// A constraint of the callee, over the types the call fixed so far ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone)]
struct FlexibleGoal {
    /// The class the goal is of.
    class: EntityLoc<ClassLoc>,
    /// The arguments, which may still hold inference variables.
    args: Vec<InferTy>,
}

/// What an entry names, where it supplies a goal ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
struct EntryMatch {
    /// The list the entry is written in.
    list: usize,
    /// The place of the entry in its list.
    entry: usize,
    /// What the entry names.
    source: EntrySource,
    /// The application of the dictionary the entry names.
    application: ClassApplication,
    /// The superclass dictionary the entry supplies, where the goal is a superclass of what
    /// the entry names: the field to project and the application of the projection.
    projection: Option<(u32, ClassApplication)>,
    /// The goals the impl's context binds, substituted with the match, in declaration order.
    context: Vec<ClassApplication>,
    /// What the entry fixed the named impl's parameters to.
    parameters: Vec<Ty>,
    /// The list the entry's own braces hold, if it writes some.
    nested: Option<usize>,
}

/// What the name of an entry denotes ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
enum EntryName {
    /// A binder of the enclosing declaration, by its index among the declaration's
    /// constraints.
    Binder(usize),
    /// An impl, which may be explicit.
    Implementation(EntityLoc<ImplLoc>),
    /// An impl declared in a `local` block of the enclosing body ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImpl(LocalImplId),
}

/// What an entry names ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
enum EntrySource {
    /// A binder of the enclosing declaration, by its index among the declaration's constraints.
    Assumption(usize),
    /// An impl, which may be explicit.
    Implementation(EntityLoc<ImplLoc>),
    /// An impl declared in a `local` block of the enclosing body ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImpl(LocalImplId),
}

impl DictionaryLists {
    /// The lists of one call: its own list, and the lists the entries write.
    fn new(dictionaries: &[DictionaryEntryData]) -> (Self, usize) {
        let mut lists = Self::default();
        let root = lists.add(dictionaries, None);

        (lists, root)
    }

    /// Adds a list written in `parent`, and returns its id.
    fn add(&mut self, dictionaries: &[DictionaryEntryData], parent: Option<usize>) -> usize {
        let id = self.lists.len();
        self.lists.push(DictionaryList {
            entries: Vec::new(),
            parent,
        });

        let mut entries = Vec::with_capacity(dictionaries.len());

        for dictionary in dictionaries {
            let (binder, entry) = match dictionary {
                DictionaryEntryData::Plain(entry) => (None, entry),
                DictionaryEntryData::Named { binder, entry } => (Some(binder.clone()), entry),
            };
            let nested = if entry.dictionaries.is_empty() {
                None
            } else {
                Some(self.add(&entry.dictionaries, Some(id)))
            };

            entries.push(DictionaryEntry {
                binder,
                name: entry.name.clone(),
                type_args: entry.type_args.clone(),
                nested,
                used: false,
            });
        }

        self.lists[id].entries = entries;

        id
    }

    /// Records that a goal used an entry.
    fn mark_used(&mut self, list: usize, entry: usize) {
        if let Some(entry) = self.lists[list].entries.get_mut(entry) {
            entry.used = true;
        }
    }
}

/// The check of one body.
struct Checker<'a> {
    /// The entity the body belongs to, as the HIR names it.
    owner: BodyEntityLoc,
    /// The inference engine of this check.
    engine: Engine,
    /// The surface of the module the body belongs to.
    tree: &'a ItemTree,
    /// The body.
    body: &'a Body,
    /// What resolves the paths of the module, and of the body.
    resolver: PathResolver<'a>,
    /// What the check reads of the rest of the project.
    deps: &'a CheckDeps,
    /// What the patterns of the body are bound to, generalized where a `let` generalized them.
    bindings: FxHashMap<PatId, Scheme>,
    /// The type of every function declared inside the body, in the order they are checked.
    local_types: FxIndexMap<LocalDefId, InferTy>,
    /// The type of every expression checked so far.
    expr_types: FxIndexMap<ExprId, InferTy>,
    /// The type of every pattern checked so far.
    pat_types: FxIndexMap<PatId, InferTy>,
    /// What every path expression that names a constructor or a selector denotes.
    value_members: FxIndexMap<ExprId, ValueMember>,
    /// What every pattern path that names a constructor or a type pattern denotes.
    pattern_members: FxIndexMap<PatId, PatternMember>,
    /// What every call instantiated its callee with, which its constraints are read through.
    instantiations: FxHashMap<ExprId, Instantiation>,
    /// The dictionaries every call passes, in the order its constraints are declared.
    evidence: FxIndexMap<ExprId, Vec<Evidence>>,
    /// The goals the body discharged so far, with the dictionary each one built ([ADR-0037]).
    ///
    /// The records are materialized at the end, when every variable the goals held is what the
    /// body made of it.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    goal_records: Vec<PendingGoalRecord>,
    /// The calls written through a class, with the goals their `{}` lists fill ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    dictionary_methods: FxIndexMap<ExprId, PendingDictionaryMethod>,
    /// The impls declared in the `local` blocks the check is inside, innermost last
    /// ([ADR-0036]).
    ///
    /// The layer is lexical: an impl of a block is visible in the block's items and its `in`
    /// expression, and popping the block leaves it behind.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    local_impls: Vec<crate::goal::LocalImplApplication>,
    /// What checking the impls of the body left, which the MIR lowering reads to build their
    /// dictionaries ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    local_impls_checked: FxIndexMap<LocalImplId, mlkc_hir_ty::CheckedLocalImpl>,
    /// The context of the local impl whose member is being checked, on top of the constraints
    /// of the declaration ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    local_assumptions: Vec<ClassApplication>,
    /// The local impl whose declaration is being checked, whose equations apply to the
    /// signatures and bodies of its own members ([ADR-0036]).
    ///
    /// It is not in the layer of [`Self::local_impls`] until its members are checked: the
    /// context and the superclass goals of the impl are searched without it.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    local_impl_self: Option<crate::goal::LocalImplApplication>,
    /// The methods the enclosing class or impl declares, which a member body names directly.
    class_members: FxHashMap<Name, (mlkc_hir_def::MemberLoc, Ty)>,
    /// The names of the constraint binders of the enclosing declaration, in declaration order,
    /// which a qualified call reads a member through ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    binder_names: Vec<Name>,
    /// The associated-type equations the enclosing declaration ascribes ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    givens: Vec<ConstraintEquation>,
    /// The goals a call left open, to be discharged when the body is done ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    deferred: Vec<DeferredGoal>,
    /// The deferred goals a split has already reported a mistake about, by the call and the
    /// index of the goal in it.
    split_reported: Vec<(ExprId, usize)>,
    /// What the check found, in the order of the body.
    diagnostics: Vec<TypeDiag>,
}

/// A call written through a class, and the goals its `{}` list fills ([ADR-0037]).
///
/// The class dictionary is the first goal; the rest are the method's own constraints.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
struct PendingDictionaryMethod {
    /// The class the call names.
    class: EntityLoc<ClassLoc>,
    /// The method the class declares.
    member: mlkc_hir_def::MemberLoc,
    /// The superclass the method belongs to, by its place among the class's superclasses.
    superclass: Option<u32>,
    /// The class's arguments, as the call's types fixed them.
    args: Vec<InferTy>,
    /// The place of the class dictionary among the call's evidence operands.
    dictionary: usize,
    /// The goals the call discharges, the class dictionary first.
    goals: Vec<Option<FlexibleGoal>>,
    /// The binder names of the method's own constraints, which a named entry fills.
    names: Vec<Name>,
    /// The method's own constraints as written, whose equations the call honors.
    constraints: Vec<ClassApplication>,
    /// The equations the method ascribes.
    equations: Vec<ConstraintEquation>,
    /// The class parameters the method type was instantiated at, and the variables they became.
    params: Vec<TypeVarId>,
    fresh: Vec<InferTy>,
}

/// What a call discharges: the goals its `{}` list fills, and what its ascriptions mean
/// ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
struct CallGoals {
    /// One goal per slot, in declaration order; a slot with no goal is an error already.
    goals: Vec<Option<FlexibleGoal>>,
    /// The binder names of the callee's own constraints, which a named entry fills.
    names: Vec<Name>,
    /// The slot the first name of `names` fills: a class call writes its class dictionary
    /// before the method's own constraints, and that slot has no binder name.
    names_offset: usize,
    /// The constraints as written, which the equations of the call are read against.
    constraints: Vec<ClassApplication>,
    /// The equations the callee ascribes.
    equations: Vec<ConstraintEquation>,
    /// The parameters the callee's signature was instantiated at, and the variables it became.
    params: Vec<TypeVarId>,
    fresh: Vec<InferTy>,
    /// The class a class-qualified call names, and its method, when the first goal is the class
    /// dictionary a call may write or leave to search.
    class_call: Option<(Name, Name)>,
}

/// A goal a call left for the end of the body, and the evidence slot it fills ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
struct DeferredGoal {
    /// The callee whose evidence the goal fills.
    callee: ExprId,
    /// Which of the callee's constraints it is, in declaration order.
    index: usize,
    /// The goal, over the variables the call left.
    goal: FlexibleGoal,
    /// The call the goal is reported at.
    expr: ExprId,
}

/// A discharged goal whose record is written when the body is done ([ADR-0037]).
///
/// A goal of a call still holds the variables the call left when it is discharged, and its
/// record says what the body made of them; a goal of a declaration is rigid already.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
struct PendingGoalRecord {
    /// The goal, over the variables the discharge left.
    goal: PendingGoal,
    /// Where the dictionary comes from.
    source: GoalSource,
    /// The dictionary expression the check built.
    evidence: Evidence,
}

/// The goal of a pending record: one a call left, or one a declaration wrote rigidly.
#[derive(Debug, Clone)]
enum PendingGoal {
    /// A goal over the variables of the body.
    Flexible(FlexibleGoal),
    /// A goal over the types a declaration wrote.
    Rigid(ClassApplication),
}

impl Checker<'_> {
    /// Where a diagnostic about the body as a whole is: the entity that owns it, or the class
    /// or impl a method belongs to.
    fn place(&self) -> TypePlace {
        TypePlace::Entity(self.owner.place_item())
    }

    /// The normal form of a type under the equations the body ascribes ([ADR-0036], [ADR-0038]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn normalize_given(&self, ty: Ty) -> Ty {
        let ty = normalize_type(self.deps, &self.givens, ty);

        self.reduce_locals(ty, &mut Vec::new())
    }

    /// The normal form of a type under the equations of the local impls in scope ([ADR-0036]).
    ///
    /// A local impl is not in any module's table, so the canonical surfaces do not reduce the
    /// projection it equations: the layer of the block does, by matching the head the way
    /// search does ([ADR-0037]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn reduce_locals(
        &self,
        ty: Ty,
        stack: &mut Vec<(LocalImplId, EntityLoc<AssocLoc>, Vec<Ty>)>,
    ) -> Ty {
        match ty {
            Ty::Project { class, assoc, args } => {
                let args: Vec<Ty> = args
                    .into_iter()
                    .map(|arg| self.reduce_locals(arg, stack))
                    .collect();

                self.local_equation(&class, &assoc, &args, stack)
                    .unwrap_or(Ty::Project { class, assoc, args })
            },
            Ty::Adt { adt, args } => {
                Ty::Adt {
                    adt,
                    args: args
                        .into_iter()
                        .map(|arg| self.reduce_locals(arg, stack))
                        .collect(),
                }
            },
            Ty::Fn { params, ret } => {
                Ty::Fn {
                    params: params
                        .into_iter()
                        .map(|param| self.reduce_locals(param, stack))
                        .collect(),
                    ret: Box::new(self.reduce_locals(*ret, stack)),
                }
            },
            Ty::App { fun, args } => {
                Ty::app(
                    self.reduce_locals(*fun, stack),
                    args.into_iter()
                        .map(|arg| self.reduce_locals(arg, stack))
                        .collect(),
                )
            },
            Ty::Dict { class, args } => {
                Ty::Dict {
                    class,
                    args: args
                        .into_iter()
                        .map(|arg| self.reduce_locals(arg, stack))
                        .collect(),
                }
            },
            Ty::Lam { kind, body, .. } => Ty::lam(kind, self.reduce_locals(*body, stack)),
            other => other,
        }
    }

    /// The equation a local impl in scope gives a projection, applied to its arguments.
    ///
    /// A projection that would read itself stays as it is, the way the canonical reducer
    /// treats one ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn local_equation(
        &self,
        class: &EntityLoc<ClassLoc>,
        assoc: &EntityLoc<AssocLoc>,
        args: &[Ty],
        stack: &mut Vec<(LocalImplId, EntityLoc<AssocLoc>, Vec<Ty>)>,
    ) -> Option<Ty> {
        let applications = self
            .local_impls
            .iter()
            .rev()
            .chain(self.local_impl_self.iter());

        for application in applications {
            if application.head.class() != class {
                continue;
            }

            let Some(equation) = application
                .equations
                .iter()
                .find(|equation| equation.assoc() == assoc)
            else {
                continue;
            };

            let arity = application.head.args().len();

            if args.len() < arity {
                continue;
            }

            let (subject, own) = args.split_at(arity);

            if equation.parameters().len() != own.len() {
                continue;
            }

            let projection = (application.implementation, assoc.clone(), args.to_vec());

            if stack.contains(&projection) {
                continue;
            }

            let owns = |var: &TypeVarId| matches!(&var.owner, TypeVarOwner::Local(LocalDefId::Impl(id)) if *id == application.implementation);
            let Some(bindings) =
                mlkc_hir_ty::match_arguments(application.head.args(), subject, &owns)
            else {
                continue;
            };
            let parameters = &application.parameters;
            let values: Vec<Ty> = parameters
                .iter()
                .map(|parameter| {
                    bindings
                        .iter()
                        .find(|(var, _)| &Ty::Param(var.clone()) == parameter)
                        .map_or_else(|| parameter.clone(), |(_, bound)| bound.clone())
                })
                .collect();
            let reduced = equation.ty().substitute(parameters, &values);
            let reduced = reduced.substitute(equation.parameters(), own);
            let reduced = normalize_type(self.deps, &self.givens, reduced);

            stack.push(projection);
            let reduced = self.reduce_locals(reduced, stack);
            stack.pop();

            return Some(reduced);
        }

        None
    }

    /// Checks the body: its parameters against the signature, and its root against the result.
    fn run(&mut self) {
        let signature = self
            .deps
            .types(self.owner.module())
            .and_then(|types| types.signature_of(&self.owner))
            .cloned()
            .map(|ty| self.normalize_given(ty));

        let (root, expected) = match signature {
            Some(Ty::Fn { params, ret }) => {
                let pats = self.body.params();

                if pats.len() != params.len() {
                    self.report_at(
                        TypeError::ParameterCount {
                            expected: params.len(),
                            found: pats.len(),
                        },
                        self.place(),
                    );
                }

                for (index, pat) in pats.iter().enumerate() {
                    let ty = params.get(index).map_or(InferTy::Error, InferTy::of);
                    let scheme = Scheme {
                        ty,
                        params: Vec::new(),
                    };
                    self.bind_irrefutable(*pat, &scheme);
                }

                (self.body.root(), InferTy::of(&ret))
            },
            // A body that is not a function, a constant above all: checked against its type.
            Some(ty) => (self.body.root(), InferTy::of(&ty)),
            None => {
                self.report_at(TypeError::MissingSignature, self.place());

                (self.body.root(), InferTy::Error)
            },
        };

        self.check(root, &expected);
        self.finish_deferred();
    }

    /// Discharges the goals a call left open, at the variables the body ended with ([ADR-0037]).
    ///
    /// A goal that is concrete at the end is solved and its evidence fills the slot the call
    /// left; one that still holds a variable is a mistake, because there is no defaulting.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn finish_deferred(&mut self) {
        self.resolve_splits();

        let deferred = std::mem::take(&mut self.deferred);

        for goal in deferred {
            if self.split_reported.contains(&(goal.callee, goal.index)) {
                continue;
            }

            let Some(rigid) = self.rigid_goal(&goal.goal) else {
                let displayed = self.displayed_goal(&goal.goal);

                self.report(TypeError::DeferredConstraint { goal: displayed }, goal.expr);
                continue;
            };

            let assumptions = self.assumptions();
            let solver = crate::goal::Solver::new(self.deps, self.owner.module(), &assumptions)
                .with_locals(&self.local_impls);
            let result = solver.solve(&rigid);

            match result {
                crate::goal::GoalResult::Solved(found) => {
                    if let Some(source) = Self::goal_source(&found) {
                        self.record_goal(goal.goal.clone(), source, &found);
                    }

                    if let Some(slot) = self
                        .evidence
                        .get_mut(&goal.callee)
                        .and_then(|evidence| evidence.get_mut(goal.index))
                    {
                        *slot = found;
                    }
                },
                crate::goal::GoalResult::Unsatisfied { explicit, dropped } => {
                    self.report(
                        TypeError::UnsatisfiedConstraint {
                            goal: rigid,
                            explicit: explicit.into_iter().map(|entity| entity.item).collect(),
                            dropped: dropped_candidates(dropped),
                        },
                        goal.expr,
                    );
                },
                crate::goal::GoalResult::Ambiguous {
                    implementations,
                    locals,
                    binders,
                } => {
                    self.report(
                        TypeError::AmbiguousConstraint {
                            goal: rigid,
                            implementations: implementations
                                .into_iter()
                                .map(|entity| entity.item)
                                .collect(),
                            locals,
                            binders,
                        },
                        goal.expr,
                    );
                },
                crate::goal::GoalResult::Deferred => {
                    self.report(TypeError::DeferredConstraint { goal: rigid }, goal.expr);
                },
            }
        }
    }

    /// The type of an expression, computed where nothing fixes it.
    fn infer(&mut self, expr: ExprId) -> InferTy {
        let node = self.body[expr].clone();

        let ty = match node {
            Expr::Missing => InferTy::Error,
            Expr::Literal(literal) => self.literal(expr, &literal),
            Expr::Path(path) => self.value_path(expr, path, Position::Value),
            Expr::Call {
                callee,
                args,
                dictionaries,
            } => self.call(expr, callee, &args, &dictionaries),
            Expr::Field { receiver, field } => self.field(expr, receiver, &field),
            Expr::Binary { lhs, op, rhs } => self.binary(expr, lhs, op, rhs),
            Expr::Unary { op, operand } => self.unary(op, operand),
            Expr::Let {
                pat,
                expr: init,
                body,
            } => self.let_binding(pat, init, body),
            Expr::If {
                cond,
                then_,
                arms,
                otherwise,
            } => self.if_expr(cond, then_, &arms, otherwise),
            Expr::Lambda { params, body, .. } => self.lambda(&params, body),
            Expr::Local { items, body } => self.local_expr(expr, &items, body),
            Expr::Match { scrutinee, arms } => self.match_expr(expr, scrutinee, &arms, None),
        };

        self.record_expr(expr, ty.clone());
        ty
    }

    /// Checks an expression where something fixes its type.
    ///
    /// A `let` propagates the expectation into its own body; everything else is inferred and
    /// then unified with what the place expects.
    fn check(&mut self, expr: ExprId, expected: &InferTy) {
        if let Expr::Let {
            pat,
            expr: init,
            body,
        } = self.body[expr].clone()
        {
            self.engine.enter();
            let init_ty = self.infer(init);
            self.engine.leave();

            let scheme = self.engine.generalize(&init_ty);
            self.bind_irrefutable(pat, &scheme);
            self.check(body, expected);
            self.record_expr(expr, expected.clone());

            return;
        }

        // An `if` propagates the expectation into every branch of it: the branches are the
        // expressions the place expects a value from, and a mistake is reported where the
        // branch that is one is written. An `if` without an `else` is a `Unit` whatever the
        // place expects: what its arms are is checked against `Unit`, and the whole of it
        // against the place.
        if let Expr::If {
            cond,
            then_,
            arms,
            otherwise,
        } = self.body[expr].clone()
        {
            let boolean = self.builtin(Builtin::Boolean);
            self.check(cond, &boolean);

            if let Some(otherwise) = otherwise {
                self.check(then_, expected);

                for arm in &arms {
                    self.check(arm.cond, &boolean);
                    self.check(arm.body, expected);
                }

                self.check(otherwise, expected);
                self.record_expr(expr, expected.clone());
            } else {
                let unit = self.builtin(Builtin::Unit);
                self.check(then_, &unit);

                for arm in &arms {
                    self.check(arm.cond, &boolean);
                    self.check(arm.body, &unit);
                }

                let expected = self.engine.repr(expected);

                match self.engine.unify(&expected, &unit) {
                    Ok(()) => {
                        let recorded = if expected.is_error() { unit } else { expected };
                        self.record_expr(expr, recorded);
                    },
                    Err(error) => {
                        self.report_unify(error, expr);
                        self.record_expr(expr, InferTy::Error);
                    },
                }
            }

            return;
        }

        // A `match` propagates the expectation into the body of every arm: the arms are the
        // expressions the place expects a value from, and the patterns are matched against the
        // type of the value.
        if let Expr::Match { scrutinee, arms } = self.body[expr].clone() {
            self.match_expr(expr, scrutinee, &arms, Some(expected));
            self.record_expr(expr, expected.clone());

            return;
        }

        let found = self.infer(expr);
        let expected = self.engine.repr(expected);

        match self.engine.unify(&expected, &found) {
            Ok(()) => {
                // What is recorded is what the expression is: the expectation, unless it is a
                // mistake and the expression is something more specific.
                let recorded = if expected.is_error() { found } else { expected };
                self.record_expr(expr, recorded);
            },
            Err(error) => {
                self.report_unify(error, expr);
                self.record_expr(expr, InferTy::Error);
            },
        }
    }

    /// The type of a field read: the type of the total label, with the data's parameters
    /// replaced by the arguments of the receiver's type ([ADR-0035]).
    ///
    /// A label that is not total, a value that is not a data type, and a value whose type the
    /// check does not know are what a field read cannot be, and each is reported where it is
    /// written.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn field(&mut self, expr: ExprId, receiver: ExprId, field: &Name) -> InferTy {
        let receiver_ty = self.infer(receiver);
        let represented = self.engine.repr(&receiver_ty);

        let InferTy::Adt { adt, args } = represented else {
            match represented {
                InferTy::Error => return InferTy::Error,
                other => {
                    let ty = self.engine.zonk(&other);
                    self.report(
                        TypeError::NoField {
                            ty,
                            field: field.clone(),
                        },
                        expr,
                    );

                    return InferTy::Error;
                },
            }
        };
        let Some(shape) = self.data(&adt) else {
            return InferTy::Error;
        };
        let Some(field_ty) = shape.total_label(field).cloned() else {
            self.report(
                TypeError::NoField {
                    ty: Ty::Adt {
                        adt,
                        args: args.iter().map(|arg| self.engine.zonk(arg)).collect(),
                    },
                    field: field.clone(),
                },
                expr,
            );

            return InferTy::Error;
        };
        let params: Vec<mlkc_hir_def::TypeVarId> = shape
            .parameters()
            .iter()
            .filter_map(|param| {
                match param {
                    Ty::Param(var) => Some(var.clone()),
                    _ => None,
                }
            })
            .collect();

        self.engine
            .substitute_params(&InferTy::of(&field_ty), &params, &args)
    }

    /// The type of a literal: an integer is `Int`, a truth value is `Bool`, and a string is
    /// `String`.
    ///
    /// An integer literal that does not fit the 31-bit representation of `Int` is the check's to
    /// report: the representation is what the type means ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    fn literal(&mut self, expr: ExprId, literal: &Literal) -> InferTy {
        if let Literal::Int(value) = literal
            && !(INT_MIN..=INT_MAX).contains(value)
        {
            self.report(TypeError::IntOutOfRange { value: *value }, expr);
        }

        self.literal_type(literal)
    }

    /// The type a literal has, which is what a literal pattern is matched against as well.
    fn literal_type(&self, literal: &Literal) -> InferTy {
        match literal {
            Literal::Int(_) => self.builtin(Builtin::Int),
            Literal::Bool(_) => self.builtin(Builtin::Boolean),
            Literal::Str(_) => self.builtin(Builtin::String),
        }
    }

    /// Checks a `match`: the value, the patterns matched against it, and the body of every arm.
    ///
    /// The value is inferred once, and every pattern is bound against its type: an arm binds
    /// its names for its own body and no other. The bodies are checked against one type, which
    /// is what the place expects where the match is checked and a fresh variable where it is
    /// inferred. The arms are then checked for coverage, which is the usefulness analysis of
    /// [ADR-0035] restricted to the constructors the check knows.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn match_expr(
        &mut self,
        expr: ExprId,
        scrutinee: ExprId,
        arms: &[MatchArm],
        expected: Option<&InferTy>,
    ) -> InferTy {
        let scrutinee_ty = self.infer(scrutinee);
        let scheme = Scheme {
            ty: scrutinee_ty.clone(),
            params: Vec::new(),
        };
        let result = expected.cloned().unwrap_or_else(|| self.engine.fresh_var());

        for arm in arms {
            self.bind_pat(arm.pat, &scheme);
            self.check(arm.body, &result);
        }

        let scrutinee = self.engine.zonk(&scrutinee_ty);
        let matrix: Vec<Vec<Option<PatId>>> = arms.iter().map(|arm| vec![Some(arm.pat)]).collect();

        // A value whose type is a mistake is what another error reported; a coverage report on
        // top of it would say nothing a reader can act on.
        if !scrutinee.is_error() && !self.covers(&matrix, &[scrutinee]) {
            self.report(TypeError::NonExhaustiveMatch, expr);
        }

        result
    }

    /// Whether the patterns of `matrix` cover every value of the types of `tys`.
    ///
    /// This is the usefulness analysis of [ADR-0035] for the pattern language the check reads:
    /// a wildcard column covers whatever the type is, a closed data type is covered when every
    /// constructor is, and an open data type, `Int`, and `String` need a wildcard because the
    /// values they can hold are more than the check enumerates. `Bool` is enumerated, and
    /// a constructor's fields are checked position by position.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn covers(&mut self, matrix: &[Vec<Option<PatId>>], tys: &[Ty]) -> bool {
        if tys.is_empty() {
            return true;
        }

        // A row covers every value of the first column when its head is a wildcard, a binding,
        // or --- a column a constructor's fields were expanded into --- no pattern at all.
        let defaults: Vec<Vec<Option<PatId>>> = matrix
            .iter()
            .filter(|row| {
                match row.first() {
                    None | Some(None) => true,
                    Some(Some(pat)) => self.is_irrefutable_head(*pat),
                }
            })
            .map(|row| row[1..].to_vec())
            .collect();

        // A row whose head is irrefutable covers every value of the first column: if the rest
        // of the row covers the rest of the columns, the matrix is covered, whatever the type
        // enumerates. The check comes before the constructors are enumerated because a field of
        // a recursive type would otherwise be expanded forever.
        if !defaults.is_empty() && self.covers(&defaults, &tys[1..]) {
            return true;
        }

        let ty = &tys[0];

        match ty {
            // The type of a mistake is what another report covers; the rest of the row still
            // has to cover what it can.
            Ty::Error => true,
            // A function, a type parameter, a binder of a type lambda, and an application have
            // no constructors to enumerate.
            Ty::Fn { .. }
            | Ty::Param(_)
            | Ty::App { .. }
            | Ty::Project { .. }
            | Ty::Dict { .. }
            | Ty::Arrow
            | Ty::Bound(_)
            | Ty::Lam { .. } => !defaults.is_empty() && self.covers(&defaults, &tys[1..]),
            Ty::Adt { adt, args } => {
                let builtins = self.deps.builtins();

                if adt.is(builtins.boolean()) {
                    for value in [false, true] {
                        let specialized = self.specialize_literal(matrix, value);

                        if !self.covers(&specialized, &tys[1..]) {
                            return false;
                        }
                    }

                    return true;
                }

                if adt.is(builtins.unit()) || adt.is(builtins.int()) || adt.is(builtins.string()) {
                    return !defaults.is_empty() && self.covers(&defaults, &tys[1..]);
                }

                let Some(shape) = self.data(adt) else {
                    return !defaults.is_empty() && self.covers(&defaults, &tys[1..]);
                };

                // Openness is a fact about what the module shows, and inside the module that
                // declares the type every constructor is visible: a match over all of them is
                // exhaustive there.
                if shape.is_open() && shape.adt().module() != Some(self.owner.module()) {
                    return !defaults.is_empty() && self.covers(&defaults, &tys[1..]);
                }

                for constructor in 0..shape.constructors().len() {
                    let mut fields: Vec<Ty> = shape
                        .full_fields(constructor)
                        .map(|field| field.ty.substitute(shape.parameters(), args))
                        .collect();
                    fields.extend_from_slice(&tys[1..]);

                    let specialized = self.specialize_constructor(
                        matrix,
                        adt,
                        constructor,
                        shape.constructors()[constructor].fields.len() + shape.header().len(),
                    );

                    if !self.covers(&specialized, &fields) {
                        return false;
                    }
                }

                true
            },
        }
    }

    /// Whether a pattern at the head of a row matches every value of its column.
    fn is_irrefutable_head(&self, pat: PatId) -> bool {
        matches!(self.body[pat], Pat::Wildcard | Pat::Bind(_))
    }

    /// The rows of `matrix` that survive a `Bool` literal of `value`.
    fn specialize_literal(
        &self,
        matrix: &[Vec<Option<PatId>>],
        value: bool,
    ) -> Vec<Vec<Option<PatId>>> {
        matrix
            .iter()
            .filter(|row| {
                match row.first() {
                    None | Some(None) => true,
                    Some(Some(pat)) => {
                        match &self.body[*pat] {
                            Pat::Wildcard | Pat::Bind(_) => true,
                            Pat::Literal(Literal::Bool(found)) => *found == value,
                            _ => false,
                        }
                    },
                }
            })
            .map(|row| row[1..].to_vec())
            .collect()
    }

    /// The rows of `matrix` that survive one constructor, with its fields as the columns.
    fn specialize_constructor(
        &self,
        matrix: &[Vec<Option<PatId>>],
        adt: &AdtRef,
        constructor: usize,
        field_count: usize,
    ) -> Vec<Vec<Option<PatId>>> {
        let mut specialized = Vec::new();

        for row in matrix {
            let fields: Vec<Option<PatId>> = match row.first() {
                None | Some(None) => vec![None; field_count],
                Some(Some(pat)) => {
                    match &self.body[*pat] {
                        Pat::Wildcard | Pat::Bind(_) => vec![None; field_count],
                        Pat::Path(_) => {
                            match self.pattern_constructor(*pat) {
                                Some((data, found)) if &data == adt && found == constructor => {
                                    vec![None; field_count]
                                },
                                _ => continue,
                            }
                        },
                        Pat::Constructor { args, .. } => {
                            match self.pattern_constructor(*pat) {
                                Some((data, found)) if &data == adt && found == constructor => {
                                    self.pattern_fields(*pat, args, constructor, field_count)
                                },
                                _ => continue,
                            }
                        },
                        _ => continue,
                    }
                },
            };

            let mut specialized_row = fields;
            specialized_row.extend_from_slice(&row[1..]);
            specialized.push(specialized_row);
        }

        specialized
    }

    /// The patterns of the fields of a constructor pattern, by full field position.
    fn pattern_fields(
        &self,
        pat: PatId,
        args: &[PatArg],
        _constructor: usize,
        field_count: usize,
    ) -> Vec<Option<PatId>> {
        let mut fields = vec![None; field_count];
        let named = args.iter().any(|arg| matches!(arg, PatArg::Named { .. }));

        if named {
            let Some((data, constructor)) = self.pattern_constructor(pat) else {
                return fields;
            };
            let Some(shape) = self.data(&data) else {
                return fields;
            };

            for arg in args {
                let PatArg::Named { name, pat } = arg else {
                    continue;
                };
                let Some(field) = shape.field_index(constructor, name) else {
                    continue;
                };

                fields[field] = Some(*pat);
            }
        } else {
            for (field, arg) in args.iter().enumerate().take(field_count) {
                fields[field] = Some(arg.pat());
            }
        }

        fields
    }

    /// The data type and the constructor a pattern matches, where the check resolved it.
    fn pattern_constructor(&self, pat: PatId) -> Option<(AdtRef, usize)> {
        let member = self.pattern_members.get(&pat)?;

        match member {
            PatternMember::Constructor(loc) => {
                let shape = self.data(&loc.data)?;

                shape
                    .constructor_named(&loc.name)
                    .map(|constructor| (loc.data.clone(), constructor))
            },
            PatternMember::TypePattern(loc) => {
                let data = AdtRef::Module(loc.data.clone());
                let shape = self.data(&data)?;

                shape
                    .type_pattern_constructor()
                    .map(|constructor| (data, constructor))
            },
        }
    }

    /// The resolved shape of a data type, where the check was given the surface of its module
    /// or checked the block that declares it.
    fn data(&self, adt: &AdtRef) -> Option<DataTypes> {
        match adt {
            AdtRef::Module(adt) => self.deps.types(adt.module)?.data(adt).cloned(),
            AdtRef::Local(id) => self.resolver.local_data(*id).cloned(),
        }
    }

    /// The type of a path written where a value belongs.
    ///
    /// A bare name is a binding of the body, a function declared inside one, an entity of the
    /// module, or a constructor; a name after a data type is a constructor, a selector, or a
    /// mistake. What the path denotes is the resolver's to find, and this reads the answer
    /// ([ADR-0035], [ADR-0038]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn value_path(&mut self, expr: ExprId, path: PathId, position: Position) -> InferTy {
        let path = self.body[path].clone();

        match path.anchor.clone() {
            PathAnchor::Binding(pat) => {
                // A binding is a value, and a value has no type parameters to instantiate.
                self.reject_arguments(&path.root_args, expr);

                match self.bindings.get(&pat) {
                    Some(scheme) => {
                        let scheme = scheme.clone();
                        self.engine.instantiate(&scheme.ty, &scheme.params)
                    },
                    // A binding the lowering resolved is a binding this check bound; one that is
                    // not is broken input, and errors absorb it.
                    None => InferTy::Error,
                }
            },
            // A function declared inside a body: the type of it where a call reads it, and no
            // value at all, the way the name of a function of a module is ([ADR-0018]).
            //
            // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
            PathAnchor::Local(local) => self.local_value(expr, &path, local, position),
            // A type variable is a type, and a value belongs here.
            PathAnchor::TypeVar(_) | PathAnchor::Bound(_) => {
                self.report(
                    TypeError::NotAValue {
                        name: path.root.name().cloned().unwrap_or_else(Name::missing),
                    },
                    expr,
                );

                InferTy::Error
            },
            PathAnchor::Unresolved
            | PathAnchor::Item(_)
            | PathAnchor::Use(_)
            | PathAnchor::Project(_) => {
                // A member of a class a constraint binder holds: `show-a::show` names the
                // method of the class the binder is a dictionary of ([ADR-0037]).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                if matches!(path.anchor, PathAnchor::Unresolved)
                    && path.root_args.is_empty()
                    && path.segments.len() == 1
                    && let Some(name) = path.root.name()
                    && let Some(binder) = self.binder_names.iter().position(|binder| binder == name)
                    && let Some((member, ty, superclass)) =
                        self.binder_member(binder, &path.segments[0].name)
                {
                    if position == Position::Value {
                        self.report(TypeError::NotAValue { name: name.clone() }, expr);

                        return InferTy::Error;
                    }

                    let own = member.clone();

                    self.value_members.insert(expr, ValueMember::Binder {
                        binder,
                        member,
                        superclass,
                    });

                    // The class parameters are the binder's already; the method's own parameters
                    // are what the use instantiates, with the type arguments it writes ([ADR-0034],
                    // [ADR-0036]).
                    //
                    // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
                    // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                    return self.instantiate_member(&own, &ty, &path.segments[0].args, expr);
                }

                // A member of the enclosing class is named directly in a body of the class:
                // the dictionary of the class is the implicit one, and the method is a field
                // of it ([ADR-0036]).
                //
                // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                if matches!(path.anchor, PathAnchor::Unresolved)
                    && path.segments.is_empty()
                    && let Some(name) = path.root.name()
                    && let Some((member, ty)) = self.class_members.get(name).cloned()
                {
                    if position == Position::Value {
                        self.report(TypeError::NotAValue { name: name.clone() }, expr);

                        return InferTy::Error;
                    }

                    self.value_members
                        .insert(expr, ValueMember::Member(member.clone()));

                    return self.instantiate_member(&member, &ty, &path.root_args, expr);
                }

                // A method of a class called through the class: `Show::show{show-int}(x)`
                // ([ADR-0037] §10.1).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                if matches!(path.anchor, PathAnchor::Unresolved | PathAnchor::Use(_))
                    && path.root_args.is_empty()
                    && path.segments.len() == 1
                    && let Some(ty) = self.class_call(expr, &path, position)
                {
                    return ty;
                }

                let (member, mut errors) = self.resolver.value_member(&path);

                for error in errors.drain(..) {
                    self.report(error, expr);
                }

                match member {
                    Some(ValueMember::Entity(entity)) => {
                        // The name of a function is what a call calls, and not a value the
                        // language has: a lambda is how a value of a function is written.
                        if position == Position::Value && entity.item.kind() == ItemKind::Function {
                            self.report(TypeError::NotAValue { name: path.name() }, expr);

                            InferTy::Error
                        } else {
                            self.entity_value(expr, &entity, written_arguments(&path))
                        }
                    },
                    Some(ValueMember::Constructor(loc)) => {
                        self.constructor_at(
                            expr,
                            loc,
                            position,
                            path.name(),
                            written_arguments(&path),
                        )
                    },
                    Some(ValueMember::Selector(loc)) => {
                        self.selector_at(expr, loc, position, path.name(), written_arguments(&path))
                    },
                    // A member of the enclosing class and a member of a binder's class are
                    // recorded where the name is read; the resolver never answers with one.
                    Some(ValueMember::Member(member)) => {
                        self.class_members.get(&member.name).cloned().map_or(
                            InferTy::Error,
                            |(declared, ty)| {
                                self.instantiate_member(
                                    &declared,
                                    &ty,
                                    written_arguments(&path),
                                    expr,
                                )
                            },
                        )
                    },
                    Some(ValueMember::Binder { member, .. }) => {
                        self.binder_member_names()
                            .get(&member.name)
                            .cloned()
                            .map_or(InferTy::Error, |ty| {
                                self.instantiate_member(
                                    &member,
                                    &ty,
                                    written_arguments(&path),
                                    expr,
                                )
                            })
                    },
                    None => InferTy::Error,
                }
            },
        }
    }

    /// How many full fields a constructor takes, where the surface holds it.
    fn constructor_arity(&self, loc: &ConstructorLoc) -> Option<usize> {
        let shape = self.data(&loc.data)?;
        let constructor = shape.constructor_named(&loc.name)?;

        Some(shape.full_field_count(constructor))
    }

    /// The type of a constructor: its full fields, then the data type.
    ///
    /// The data's parameters are the ones the use instantiates; the written type arguments fill
    /// the first of them ([ADR-0034] §3.6).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn constructor_value(
        &mut self,
        loc: &ConstructorLoc,
        written: &[TypeRef],
        expr: ExprId,
    ) -> InferTy {
        let Some(shape) = self.data(&loc.data) else {
            return InferTy::Error;
        };
        let Some(constructor) = shape.constructor_named(&loc.name) else {
            return InferTy::Error;
        };
        let ty = shape.constructor_type(constructor);

        self.instantiate_data(&loc.data, &shape, &ty, written, expr)
    }

    /// The type of a selector: the data type, then the field of the total label.
    fn selector_value(&mut self, loc: &SelectorLoc, written: &[TypeRef], expr: ExprId) -> InferTy {
        let Some(shape) = self.data(&loc.data) else {
            return InferTy::Error;
        };
        let Some(field) = shape.total_label(&loc.label).cloned() else {
            return InferTy::Error;
        };
        let data = Ty::Adt {
            adt: loc.data.clone(),
            args: shape.parameters().to_vec(),
        };
        let ty = Ty::function(vec![data], field);

        self.instantiate_data(&loc.data, &shape, &ty, written, expr)
    }

    /// A data type's constructor or selector at the parameters a use instantiates ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn instantiate_data(
        &mut self,
        data: &AdtRef,
        shape: &DataTypes,
        ty: &Ty,
        written: &[TypeRef],
        expr: ExprId,
    ) -> InferTy {
        let kinds = shape.parameter_kinds();
        let owner = data.var_owner();
        let params: Vec<TypeVarId> = (0..kinds.len())
            .map(|index| {
                TypeVarId {
                    owner: owner.clone(),
                    index: index as u32,
                }
            })
            .collect();
        let fresh = self.instantiate_written(kinds, written, expr);

        self.engine
            .substitute_params(&InferTy::of(ty), &params, &fresh)
    }

    /// The type of a name a `local` block declares, where the name is read as a value.
    ///
    /// A function declared inside a body is not a value, and a local impl is a dictionary: what
    /// the name denotes is the type of a call, which the check may read in the callee position
    /// only ([ADR-0036]). A data type is a constructor: its own name is the primary constructor
    /// when it declares one, a constructor name is a value of the constructor, and a name after
    /// the data type is a constructor or a total label ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn local_value(
        &mut self,
        expr: ExprId,
        path: &PathData,
        local: LocalDefId,
        position: Position,
    ) -> InferTy {
        match local {
            LocalDefId::Impl(_) => {
                self.report(TypeError::NotAValue { name: path.name() }, expr);

                InferTy::Error
            },
            LocalDefId::Function(_) | LocalDefId::Const(_) => {
                // A function or a constant declared inside a body declares no type parameters.
                self.reject_arguments(written_arguments(path), expr);

                if position == Position::Value {
                    self.report(TypeError::NotAValue { name: path.name() }, expr);

                    InferTy::Error
                } else {
                    // A function declared inside a body is checked before a call of it is read,
                    // and a name of one the check did not reach is broken input.
                    self.local_types
                        .get(&local)
                        .cloned()
                        .unwrap_or(InferTy::Error)
                }
            },
            LocalDefId::Data(id) => self.local_data_value(expr, path, id, position),
        }
    }

    /// The type of a name of a data type a `local` block declares, read as a value.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn local_data_value(
        &mut self,
        expr: ExprId,
        path: &PathData,
        id: LocalAdtId,
        position: Position,
    ) -> InferTy {
        let Some(shape) = self.resolver.local_data(id).cloned() else {
            return InferTy::Error;
        };

        let selected = match path.segments.as_slice() {
            [] => path.root.name().cloned(),
            [segment] => Some(segment.name.clone()),
            _ => None,
        };

        let Some(name) = selected else {
            self.report(TypeError::NotAValue { name: path.name() }, expr);

            return InferTy::Error;
        };

        let written = written_arguments(path);

        if shape.constructor_named(&name).is_some() {
            let loc = ConstructorLoc::new(AdtRef::Local(id), name.clone());

            return self.constructor_at(expr, loc, position, name, written);
        }

        if !path.segments.is_empty() && shape.total_label(&name).is_some() {
            let loc = SelectorLoc {
                data: AdtRef::Local(id),
                label: name.clone(),
            };

            return self.selector_at(expr, loc, position, name, written);
        }

        self.report(TypeError::NotAValue { name }, expr);

        InferTy::Error
    }

    /// The type of a constructor read as a value, and what the path denotes.
    ///
    /// A constructor with no fields is a value of the data type; one with fields is a function
    /// of them, and passing it on as a value is not lowered yet. Both are called where a call
    /// belongs ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn constructor_at(
        &mut self,
        expr: ExprId,
        loc: ConstructorLoc,
        position: Position,
        name: Name,
        written: &[TypeRef],
    ) -> InferTy {
        self.value_members
            .insert(expr, ValueMember::Constructor(loc.clone()));

        if position == Position::Value {
            if self.constructor_arity(&loc) == Some(0) {
                let constructor_ty = self.constructor_value(&loc, written, expr);

                match self.engine.repr(&constructor_ty) {
                    InferTy::Fn { ret, .. } => *ret,
                    _ => InferTy::Error,
                }
            } else {
                self.report(TypeError::NotAValue { name }, expr);

                InferTy::Error
            }
        } else {
            self.constructor_value(&loc, written, expr)
        }
    }

    /// The type of a selector read as a callee, and what the path denotes.
    ///
    /// A selector is a function, and a function is not a value the language has ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    fn selector_at(
        &mut self,
        expr: ExprId,
        loc: SelectorLoc,
        position: Position,
        name: Name,
        written: &[TypeRef],
    ) -> InferTy {
        self.value_members
            .insert(expr, ValueMember::Selector(loc.clone()));

        if position == Position::Value {
            self.report(TypeError::NotAValue { name }, expr);

            InferTy::Error
        } else {
            self.selector_value(&loc, written, expr)
        }
    }

    /// The type of the entity a path denotes, with the parameters of the entity replaced by
    /// fresh variables or by the type arguments the use writes ([ADR-0034] §3.6).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn entity_value(&mut self, expr: ExprId, entity: &EntityLoc, written: &[TypeRef]) -> InferTy {
        let ty = self
            .deps
            .types(entity.module())
            .and_then(|types| types.get(entity))
            .cloned();

        let Some(ty) = ty else {
            // An entity that has no type is the input being incomplete, and the body absorbs
            // it; a name that denotes an entity nothing resolved is what the resolution
            // reported.
            return InferTy::Error;
        };

        let kinds: Vec<Kind> = self
            .deps
            .types(entity.module())
            .and_then(|types| types.parameter_kinds(entity))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let owner = mlkc_hir_def::TypeVarOwner::Entity(entity.clone());
        let params: Vec<TypeVarId> = (0..kinds.len())
            .map(|index| {
                TypeVarId {
                    owner: owner.clone(),
                    index: index as u32,
                }
            })
            .collect();
        let fresh = self.instantiate_written(&kinds, written, expr);
        let ty = self
            .engine
            .substitute_params(&InferTy::of(&ty), &params, &fresh);

        // The parameters a constraint of the callee holds are the ones the signature holds:
        // the declaration writes every parameter it may use, so the list of them is complete
        // ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        self.instantiations.insert(expr, Instantiation {
            entity: entity.clone(),
            params,
            fresh,
        });

        ty
    }

    /// The kinds of the parameters the body's owner declares: its outer ones, and a member's own.
    ///
    /// A type written in a body may name them, and kind checking needs the kinds in declaration
    /// order ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn owner_kinds(&self) -> (Vec<Kind>, Vec<Kind>) {
        let Some(types) = self.deps.types(self.owner.module()) else {
            return (Vec::new(), Vec::new());
        };

        match &self.owner.item {
            BodyLoc::Function(loc) => {
                let entity = EntityLoc {
                    module: self.owner.module(),
                    item: ItemLoc::Function(loc.clone()),
                };

                (
                    types
                        .parameter_kinds(&entity)
                        .map(<[_]>::to_vec)
                        .unwrap_or_default(),
                    Vec::new(),
                )
            },
            BodyLoc::Const(_) => (Vec::new(), Vec::new()),
            BodyLoc::Member(member) => {
                let outer = match &member.owner {
                    MemberOwner::Class(class) => {
                        types
                            .class(class)
                            .map(|shape| shape.parameter_kinds().to_vec())
                    },
                    MemberOwner::Impl(implementation) => {
                        types
                            .implementation(implementation)
                            .map(|shape| shape.parameter_kinds().to_vec())
                    },
                }
                .unwrap_or_default();
                let own = types
                    .member_parameter_kinds(member)
                    .map(<[_]>::to_vec)
                    .unwrap_or_default();

                (outer, own)
            },
        }
    }

    /// The kinds of a member's own type parameters, in declaration order.
    fn member_kinds(&self, member: &MemberLoc) -> Vec<Kind> {
        let module = match &member.owner {
            MemberOwner::Class(class) => class.module,
            MemberOwner::Impl(implementation) => implementation.module,
        };

        self.deps
            .types(module)
            .and_then(|types| types.member_parameter_kinds(member))
            .map(<[_]>::to_vec)
            .unwrap_or_default()
    }

    /// The variables a use instantiates a parameter list with ([ADR-0034] §3.6).
    ///
    /// The written type arguments fill the first positions. A whole `?` is a variable of the
    /// kind of the position; an argument written out is kind-checked against it, and the holes
    /// a `?` leaves inside it become variables ([`Engine::fill_holes`]). A list longer than the
    /// parameter list is an error.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn instantiate_written(
        &mut self,
        kinds: &[Kind],
        written: &[TypeRef],
        expr: ExprId,
    ) -> Vec<InferTy> {
        if written.len() > kinds.len() {
            self.report(
                TypeError::InstantiationArity {
                    expected: kinds.len(),
                    found: written.len(),
                },
                expr,
            );
        }

        // A `?` at the end of the list is the one the tail would be left open to anyway
        // ([ADR-0034] §3.6).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        if written.len() <= kinds.len() && matches!(written.last(), Some(TypeRef::Infer)) {
            self.report(TypeError::RedundantInference, expr);
        }

        let (outer, member) = self.owner_kinds();
        let mut fresh = Vec::with_capacity(kinds.len());

        for (index, kind) in kinds.iter().enumerate() {
            let Some(written) = written.get(index) else {
                fresh.push(self.engine.fresh_var());

                continue;
            };

            // A `?` in the slot is a variable of the kind the position declares.
            if matches!(written, TypeRef::Infer) {
                fresh.push(self.engine.fresh_var());

                continue;
            }

            let (ty, found, errors) = self.resolver.argument_of_body(written, &outer, &member);

            for error in errors {
                self.report(error, expr);
            }

            if &found != kind {
                self.report(
                    TypeError::KindMismatch {
                        expected: kind.clone(),
                        found,
                    },
                    expr,
                );

                // The written type is not what the position takes; the variable keeps the call
                // checking instead of turning every use of the parameter into a second error.
                fresh.push(self.engine.fresh_var());

                continue;
            }

            let ty = self.normalize_given(ty);
            let ty = self.engine.fill_holes(&InferTy::of(&ty));

            fresh.push(ty);
        }

        fresh
    }

    /// The type of a member's use, its own parameters instantiated by the written type
    /// arguments ([ADR-0034] §3.6).
    ///
    /// The class parameters are the dictionary's already; a member's own parameters are what a
    /// use instantiates.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn instantiate_member(
        &mut self,
        member: &MemberLoc,
        ty: &Ty,
        written: &[TypeRef],
        expr: ExprId,
    ) -> InferTy {
        let kinds = self.member_kinds(member);
        let owner = mlkc_hir_def::TypeVarOwner::Member(member.clone());
        let params: Vec<TypeVarId> = (0..kinds.len())
            .map(|index| {
                TypeVarId {
                    owner: owner.clone(),
                    index: index as u32,
                }
            })
            .collect();
        let fresh = self.instantiate_written(&kinds, written, expr);

        self.engine
            .substitute_params(&InferTy::of(ty), &params, &fresh)
    }

    /// Reports the type arguments of a name that has no type parameters to instantiate.
    fn reject_arguments(&mut self, written: &[TypeRef], expr: ExprId) {
        if !written.is_empty() {
            self.report(
                TypeError::InstantiationArity {
                    expected: 0,
                    found: written.len(),
                },
                expr,
            );
        }
    }

    /// The type of a call: the callee's parameters check the arguments, and its result is the
    /// type of the call. The dictionaries the call supplies fill the constraints of the callee
    /// the entries name, and the rest are searched ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn call(
        &mut self,
        expr: ExprId,
        callee: ExprId,
        args: &[ExprId],
        dictionaries: &[DictionaryEntryData],
    ) -> InferTy {
        let callee_ty = self.callee_value(callee);
        let (params, ret) = self.function_of(callee, callee_ty, args.len());

        for (index, arg) in args.iter().enumerate() {
            let expected = params.get(index).cloned().unwrap_or(InferTy::Error);
            self.check(*arg, &expected);
        }

        self.discharge(expr, callee, dictionaries);

        ret
    }

    /// Discharges the constraints of the callee the call read ([ADR-0037]).
    ///
    /// The constraints are instantiated with the variables the callee's signature was
    /// instantiated with, so a goal is the types the arguments fixed.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn discharge(&mut self, expr: ExprId, callee: ExprId, dictionaries: &[DictionaryEntryData]) {
        // A call of a class's method written through the class writes the class's dictionary
        // first, and the method's own constraints after it ([ADR-0037] §10.1).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        if self.dictionary_methods.contains_key(&callee) {
            self.discharge_class_call(expr, callee, dictionaries);

            return;
        }

        let Some(instantiation) = self.instantiations.get(&callee).cloned() else {
            return;
        };

        let Some(constraints) = self
            .deps
            .types(instantiation.entity.module)
            .and_then(|types| types.constraints(&instantiation.entity))
            .map(<[_]>::to_vec)
        else {
            return;
        };

        let names = self
            .deps
            .types(instantiation.entity.module)
            .and_then(|types| types.constraint_names(&instantiation.entity))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let equations = self
            .deps
            .types(instantiation.entity.module)
            .and_then(|types| types.constraint_equations(&instantiation.entity))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let goals = constraints
            .iter()
            .map(|constraint| self.flexible_goal(constraint, &instantiation))
            .collect();

        self.discharge_goals(expr, callee, dictionaries, CallGoals {
            goals,
            names,
            names_offset: 0,
            constraints,
            equations,
            params: instantiation.params,
            fresh: instantiation.fresh,
            class_call: None,
        });
    }

    /// Discharges the goals a call writes, and records the evidence of its callee ([ADR-0037]).
    ///
    /// An entry the call writes fills its binder first; the rest are searched. A goal that
    /// still holds an unresolved variable is deferred, and a goal with no impl or too many is
    /// reported at the call.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn discharge_goals(
        &mut self,
        expr: ExprId,
        callee: ExprId,
        dictionaries: &[DictionaryEntryData],
        call: CallGoals,
    ) {
        let CallGoals {
            goals,
            names,
            names_offset,
            constraints,
            equations,
            params,
            fresh,
            class_call,
        } = call;
        let assumptions = self.assumptions();
        let (mut lists, root) = DictionaryLists::new(dictionaries);
        let mut slots: Vec<Option<(usize, usize)>> = vec![None; goals.len()];

        // A named entry fills the binder it names, and a flat one fills the next binder in
        // declaration order that is still open ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        for (index, entry) in lists.lists[root].entries.iter().enumerate() {
            let Some(binder) = &entry.binder else {
                if let Some(slot) = slots.iter().position(Option::is_none) {
                    slots[slot] = Some((root, index));
                }

                continue;
            };

            match names.iter().position(|name| name == binder) {
                Some(slot) if slot + names_offset < slots.len() => {
                    let slot = slot + names_offset;

                    if slots[slot].is_some() {
                        self.report(
                            TypeError::DuplicateDictionaryEntry {
                                binder: binder.clone(),
                            },
                            expr,
                        );
                    } else {
                        slots[slot] = Some((root, index));
                    }
                },
                _ => {
                    self.report(
                        TypeError::UnknownDictionaryEntry {
                            name: binder.clone(),
                        },
                        expr,
                    );
                },
            }
        }

        let mut evidence = Vec::with_capacity(goals.len());
        let mut results = Vec::new();

        for (index, goal) in goals.iter().enumerate() {
            match slots[index] {
                Some((list, entry)) => {
                    let found = self.bound_entry(expr, list, entry, &mut lists, goal.as_ref());
                    evidence.push(found);
                },
                None => {
                    let Some(flexible) = goal.as_ref() else {
                        evidence.push(Evidence::Error);
                        continue;
                    };
                    let Some(rigid) = self.rigid_goal(flexible) else {
                        // The call left the goal open; the rest of the body may fix it, and the
                        // end of the body discharges what is left ([ADR-0037]).
                        //
                        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                        self.deferred.push(DeferredGoal {
                            callee,
                            index,
                            goal: flexible.clone(),
                            expr,
                        });
                        evidence.push(Evidence::Error);

                        continue;
                    };

                    let goal = rigid;
                    let solver =
                        crate::goal::Solver::new(self.deps, self.owner.module(), &assumptions)
                            .with_locals(&self.local_impls);
                    let result = solver.solve(&goal);

                    match &result {
                        crate::goal::GoalResult::Solved(found) => {
                            evidence.push(found.clone());

                            if let Some(source) = Self::goal_source(found) {
                                self.record_goal(flexible.clone(), source, found);
                            }
                        },
                        _ => evidence.push(Evidence::Error),
                    }

                    results.push((index, goal, result));
                },
            }
        }

        self.check_ascribed_equations(expr, &constraints, &equations, &params, &fresh, &evidence);

        if !evidence.is_empty() {
            self.evidence.insert(callee, evidence);
        }

        for (index, goal, result) in results {
            match result {
                crate::goal::GoalResult::Solved(_) | crate::goal::GoalResult::Deferred => {},
                crate::goal::GoalResult::Unsatisfied { explicit, dropped } => {
                    if index == 0
                        && let Some((class, member)) = &class_call
                    {
                        self.report(
                            TypeError::ClassCallWithoutDictionary {
                                class: class.clone(),
                                member: member.clone(),
                                goal,
                            },
                            expr,
                        );
                    } else {
                        self.report(
                            TypeError::UnsatisfiedConstraint {
                                goal,
                                explicit: explicit.into_iter().map(|entity| entity.item).collect(),
                                dropped: dropped_candidates(dropped),
                            },
                            expr,
                        );
                    }
                },
                crate::goal::GoalResult::Ambiguous {
                    implementations,
                    locals,
                    binders,
                } => {
                    self.report(
                        TypeError::AmbiguousConstraint {
                            goal,
                            implementations: implementations
                                .into_iter()
                                .map(|entity| entity.item)
                                .collect(),
                            locals,
                            binders,
                        },
                        expr,
                    );
                },
            }
        }

        // Every entry must be used at least once ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        for list in &lists.lists {
            for entry in &list.entries {
                if !entry.used {
                    self.report(
                        TypeError::UnusedDictionaryEntry {
                            name: entry.name.clone(),
                        },
                        expr,
                    );
                }
            }
        }
    }

    /// Discharges the goals of a call written through a class ([ADR-0037] §10.1).
    ///
    /// The class dictionary is the first goal, like the method's own constraints after it: a
    /// call may write it first in its `{}` list, and a call that writes none leaves it to the
    /// same search every other goal uses ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn discharge_class_call(
        &mut self,
        expr: ExprId,
        callee: ExprId,
        dictionaries: &[DictionaryEntryData],
    ) {
        let Some(pending) = self.dictionary_methods.get(&callee) else {
            return;
        };
        let class = pending
            .class
            .item
            .name()
            .cloned()
            .unwrap_or_else(Name::missing);
        let member = pending.member.name.clone();
        let call = CallGoals {
            goals: pending.goals.clone(),
            names: pending.names.clone(),
            names_offset: 1,
            constraints: pending.constraints.clone(),
            equations: pending.equations.clone(),
            params: pending.params.clone(),
            fresh: pending.fresh.clone(),
            class_call: Some((class, member)),
        };

        self.discharge_goals(expr, callee, dictionaries, call);
    }

    /// Checks the associated-type equations a callee's context ascribes against the impls the
    /// call supplies ([ADR-0036]).
    ///
    /// A caller must supply an impl whose equation is the one the context ascribes; the equation
    /// never selects the impl, so the check runs after the evidence is built.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn check_ascribed_equations(
        &mut self,
        expr: ExprId,
        constraints: &[ClassApplication],
        equations: &[ConstraintEquation],
        params: &[TypeVarId],
        fresh: &[InferTy],
        evidence: &[Evidence],
    ) {
        for (index, found) in evidence.iter().enumerate() {
            let Some(constraint) = constraints.get(index) else {
                continue;
            };
            let Evidence::Impl {
                implementation,
                goal,
                ..
            } = found
            else {
                continue;
            };
            let Some(shape) = self
                .deps
                .types(implementation.module)
                .and_then(|types| types.implementation(implementation))
            else {
                continue;
            };

            for equation in equations
                .iter()
                .filter(|equation| equation.subject() == constraint && equation.own().is_empty())
            {
                let Some(found) = shape.equation_at(equation.assoc(), goal.args()) else {
                    continue;
                };
                let found = normalize_type(self.deps, &[], found);
                let expected = self.expected_equation(equation, params, fresh);

                if expected != found {
                    self.report(
                        TypeError::AscribedEquationMismatch {
                            goal: goal.clone(),
                            expected,
                            found,
                        },
                        expr,
                    );
                }
            }
        }
    }

    /// The right side of an ascribed equation at the types the call fixed.
    fn expected_equation(
        &self,
        equation: &ConstraintEquation,
        params: &[TypeVarId],
        fresh: &[InferTy],
    ) -> Ty {
        let ty = self
            .engine
            .substitute_params(&InferTy::of(equation.ty()), params, fresh);
        let ty = self.engine.zonk(&ty);

        normalize_type(self.deps, &[], ty)
    }

    /// A constraint of the callee, over the types the call fixed so far ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn flexible_goal(
        &self,
        constraint: &ClassApplication,
        instantiation: &Instantiation,
    ) -> Option<FlexibleGoal> {
        self.flexible_goal_at(constraint, &instantiation.params, &instantiation.fresh)
    }

    /// A constraint at the types a signature was instantiated with ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn flexible_goal_at(
        &self,
        constraint: &ClassApplication,
        params: &[TypeVarId],
        fresh: &[InferTy],
    ) -> Option<FlexibleGoal> {
        let mut args = Vec::with_capacity(constraint.args().len());

        for arg in constraint.args() {
            let ty = self
                .engine
                .substitute_params(&InferTy::of(arg), params, fresh);

            if ty.is_error() {
                return None;
            }

            args.push(ty);
        }

        Some(FlexibleGoal {
            class: constraint.class().clone(),
            args,
        })
    }

    /// A goal as the search reads it: every argument is a type, or the goal is not one yet.
    fn rigid_goal(&self, goal: &FlexibleGoal) -> Option<ClassApplication> {
        let mut args = Vec::with_capacity(goal.args.len());

        for arg in &goal.args {
            let ty = self.engine.zonk(arg);

            if ty.is_error() {
                return None;
            }

            args.push(ty);
        }

        Some(ClassApplication::new(goal.class.clone(), args))
    }

    /// A goal with the variables it holds read as mistakes, for a diagnostic.
    fn displayed_goal(&self, goal: &FlexibleGoal) -> ClassApplication {
        ClassApplication::new(
            goal.class.clone(),
            goal.args.iter().map(|arg| self.engine.zonk(arg)).collect(),
        )
    }

    /// Records a goal a call discharged, with the dictionary the check built for it ([ADR-0037]).
    ///
    /// A goal discharged as a mistake builds no dictionary, so it gets no record: the
    /// diagnostic is the record of a failure.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn record_goal(&mut self, goal: FlexibleGoal, source: GoalSource, evidence: &Evidence) {
        self.push_goal_record(PendingGoal::Flexible(goal), source, evidence);
    }

    /// Records a goal a declaration discharged, over the types the declaration wrote.
    fn record_rigid_goal(
        &mut self,
        goal: ClassApplication,
        source: GoalSource,
        evidence: &Evidence,
    ) {
        self.push_goal_record(PendingGoal::Rigid(goal), source, evidence);
    }

    /// The goals the records are written from, in the order the body discharged them.
    fn push_goal_record(&mut self, goal: PendingGoal, source: GoalSource, evidence: &Evidence) {
        if matches!(evidence, Evidence::Error) {
            return;
        }

        self.goal_records.push(PendingGoalRecord {
            goal,
            source,
            evidence: evidence.clone(),
        });
    }

    /// Where the dictionary of a discharged goal came from, by the evidence it built.
    ///
    /// `None` is the evidence of a mistake, which no record is written for.
    fn goal_source(evidence: &Evidence) -> Option<GoalSource> {
        match evidence {
            Evidence::Impl { .. } | Evidence::LocalImpl(_) => Some(GoalSource::Impl),
            Evidence::Assumption(_) => Some(GoalSource::Binder),
            Evidence::Project { .. } => Some(GoalSource::Projection),
            Evidence::Error => None,
        }
    }

    /// Chooses the split of every equation the check left open ([ADR-0037] §7.3).
    ///
    /// A variable applied to fewer arguments than a data type takes may become the constructor
    /// applied to a prefix of the arguments, or a type lambda over any other choice of
    /// positions. The splits of the equation are enumerated, the ones the rest of the body has
    /// already excluded are dropped, and the impl tables of the goal decide what is left: one
    /// served split is chosen, several are an ambiguity, and none is a mistake that lists the
    /// splits. A class with associated types takes no split at all ([ADR-0037] §7.3).
    ///
    /// Every equation of one variable is one decision: the type constructor has to make all of
    /// them true at once, so they are resolved together. A variable the body already fixed needs
    /// no decision, and every one of its equations is a plain type equality.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn resolve_splits(&mut self) {
        let splits = self.engine.take_splits();
        let mut decided: Vec<crate::engine::VarId> = Vec::new();

        for (index, split) in splits.iter().enumerate() {
            if decided.contains(&split.fun) {
                continue;
            }

            if !self.engine.is_var(split.fun) {
                self.check_fixed_split(split);
                continue;
            }

            // The equations of the variable are the one decision, and every later one of them
            // must hold for the choice as well, which the decision checks.
            let equations: Vec<crate::engine::FlexibleSplit> = splits[index..]
                .iter()
                .filter(|other| other.fun == split.fun)
                .cloned()
                .collect();

            self.resolve_flexible(split.fun, &equations);
            decided.push(split.fun);
        }
    }

    /// Checks the equation of a variable the check has already fixed.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn check_fixed_split(&mut self, split: &crate::engine::FlexibleSplit) {
        let found = InferTy::app(self.engine.repr_of(split.fun), split.applied.clone());
        let expected = InferTy::Adt {
            adt: split.adt.clone(),
            args: split.adt_args.clone(),
        };

        if let Err(error) = self.engine.unify(&expected, &found) {
            self.report_unify_at(error, self.place());
        }
    }

    /// Chooses the split of one variable from every equation it occurs in ([ADR-0037] §7.3).
    ///
    /// The candidates come from the first equation; a candidate is a survivor when it makes
    /// every other equation true as well, and a usable survivor when the goals the variable
    /// occurs in become rigid and find an impl. One survivor is chosen, one usable survivor
    /// among several is chosen, and the splits of none or many are what a diagnostic lists.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn resolve_flexible(
        &mut self,
        var: crate::engine::VarId,
        equations: &[crate::engine::FlexibleSplit],
    ) {
        let split = &equations[0];
        let split_list = combinations(split.adt_args.len(), split.applied.len());
        let (goals, guided) = self.split_goals(var);

        if split_list.is_empty() {
            self.report_split_mismatch(split);
            self.skip_split_goals(&goals);

            return;
        }

        let mut survivors: Vec<(Vec<usize>, Ty)> = Vec::new();
        let mut usable: Vec<(Vec<usize>, Ty)> = Vec::new();
        let mut buildable = false;

        'candidates: for positions in split_list {
            // A split is written down only when the arguments it does not capture are known;
            // one that cannot be written is no candidate at all, and the check reports the
            // goal as what the end of the body leaves ([ADR-0037] §7.3).
            //
            // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
            if self.split_lambda(split, &positions).is_none() {
                continue;
            }

            buildable = true;

            let snapshot = self.engine.clone();
            let Some(lambda) = self.apply_split(split, &positions) else {
                self.engine = snapshot;

                continue;
            };

            // A candidate has to make every other equation of the variable true: the one type
            // constructor stands on the left of all of them.
            for equation in &equations[1..] {
                let application = InferTy::app(self.engine.repr_of(var), equation.applied.clone());
                let expected = InferTy::Adt {
                    adt: equation.adt.clone(),
                    args: equation.adt_args.clone(),
                };

                if self.engine.unify(&expected, &application).is_err() {
                    self.engine = snapshot;

                    continue 'candidates;
                }
            }

            let (solved, discriminates) = self.split_solves(&goals);

            self.engine = snapshot;

            survivors.push((positions.clone(), lambda.clone()));

            if solved && discriminates {
                usable.push((positions, lambda));
            }
        }

        // No split could be written down because the type the equation would fix is itself
        // still open: the goals stay what the end of the body reports ([ADR-0037] §7.3).
        if !buildable {
            for &index in &goals {
                let goal = self.deferred[index].goal.clone();
                let displayed = self.displayed_goal(&goal);

                self.report(
                    TypeError::DeferredConstraint { goal: displayed },
                    self.deferred[index].expr,
                );
            }

            self.skip_split_goals(&goals);

            return;
        }

        let choice = match (survivors.len(), usable.len()) {
            (1, _) => Some(survivors[0].0.clone()),
            (_, 1) => Some(usable[0].0.clone()),
            (0, _) => {
                self.report_split_mismatch(split);

                None
            },
            (_, 0) if goals.is_empty() => {
                self.report_at(
                    TypeError::AmbiguousSplit {
                        goal: None,
                        splits: survivors.iter().map(|(_, ty)| ty.clone()).collect(),
                    },
                    self.place(),
                );

                None
            },
            // The only goals the variable occurs in are of classes with associated types:
            // their impls do not guide a split, and the goal is what the end of the body
            // reports ([ADR-0037] §7.3).
            //
            // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
            (_, 0) if !guided => {
                for &index in &goals {
                    let goal = self.deferred[index].goal.clone();
                    let displayed = self.displayed_goal(&goal);

                    self.report(
                        TypeError::DeferredConstraint { goal: displayed },
                        self.deferred[index].expr,
                    );
                }

                None
            },
            (_, 0) => {
                let goal = self.displayed_goal(&self.deferred[goals[0]].goal.clone());

                self.report_at(
                    TypeError::UnsatisfiedSplit {
                        goal,
                        splits: survivors.iter().map(|(_, ty)| ty.clone()).collect(),
                    },
                    self.place(),
                );

                None
            },
            _ => {
                let goal = self.displayed_goal(&self.deferred[goals[0]].goal.clone());

                self.report_at(
                    TypeError::AmbiguousSplit {
                        goal: Some(goal),
                        splits: usable.iter().map(|(_, ty)| ty.clone()).collect(),
                    },
                    self.place(),
                );

                None
            },
        };

        match choice {
            Some(positions) => {
                let applied = self.apply_split(split, &positions);

                debug_assert!(applied.is_some(), "a split that held holds");
            },
            None => self.skip_split_goals(&goals),
        }
    }

    /// The deferred goals a variable occurs in, and whether one of them may guide a split.
    ///
    /// A goal of a class with associated types never guides one: different splits would give a
    /// projection different normal forms, and the equations must stay canonical ([ADR-0037]
    /// §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn split_goals(&self, var: crate::engine::VarId) -> (Vec<usize>, bool) {
        let mut goals = Vec::new();
        let mut guided = false;

        for (index, goal) in self.deferred.iter().enumerate() {
            if !goal
                .goal
                .args
                .iter()
                .any(|arg| self.engine.mentions_var(arg, var))
            {
                continue;
            }

            goals.push(index);

            if !self.strict_class(&goal.goal.class) {
                guided = true;
            }
        }

        (goals, guided)
    }

    /// Whether a class has associated types, whose impls are strict and do not split.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn strict_class(&self, class: &EntityLoc<ClassLoc>) -> bool {
        self.deps
            .types(class.module)
            .and_then(|types| types.class(class))
            .is_some_and(|shape| !shape.associates().is_empty())
    }

    /// Whether the goals a split is for are served, and whether they tell it from the others.
    ///
    /// A goal that is rigid and finds an impl serves the split; a goal that still holds a
    /// variable is what the end of the body reports, and serves no split. Only the closed set
    /// of public searched impls guides a split: assumptions, local impls, and the private impls
    /// of the module do not, and neither does an impl of a class with associated types
    /// ([ADR-0037] §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn split_solves(&self, goals: &[usize]) -> (bool, bool) {
        let mut discriminates = false;

        for &index in goals {
            let goal = self.deferred[index].goal.clone();

            if self.strict_class(&goal.class) {
                continue;
            }

            let Some(rigid) = self.rigid_goal(&goal) else {
                return (false, discriminates);
            };
            discriminates = true;

            let result = crate::goal::Solver::new(self.deps, self.owner.module(), &[])
                .closed_only()
                .solve(&rigid);

            if !matches!(result, crate::goal::GoalResult::Solved(_)) {
                return (false, true);
            }
        }

        (true, discriminates)
    }

    /// Reports that no split makes one application the data type it has to be ([ADR-0037] §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn report_split_mismatch(&mut self, split: &crate::engine::FlexibleSplit) {
        let expected = self.engine.zonk(&InferTy::Adt {
            adt: split.adt.clone(),
            args: split.adt_args.clone(),
        });
        let found = self.engine.zonk(&InferTy::app(
            InferTy::Var(split.fun),
            split.applied.clone(),
        ));

        self.report_at(TypeError::SplitMismatch { expected, found }, self.place());
    }

    /// Marks the deferred goals a split was reported about, so that the end of the body does
    /// not report them a second time.
    fn skip_split_goals(&mut self, goals: &[usize]) {
        for &index in goals {
            let goal = &self.deferred[index];

            self.split_reported.push((goal.callee, goal.index));
        }
    }

    /// Applies the split at `positions` to the engine, and gives back the type the variable
    /// stands for.
    ///
    /// The applied arguments are matched with the positions the split captures, and the
    /// variable becomes the data type over the remaining positions: a prefix of them is the
    /// constructor's partial application, and any other choice is a type lambda ([ADR-0037] §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn apply_split(
        &mut self,
        split: &crate::engine::FlexibleSplit,
        positions: &[usize],
    ) -> Option<Ty> {
        // The applied argument at each captured position is the data type's argument there.
        for (arg, position) in split.applied.iter().zip(positions) {
            self.engine.unify(arg, &split.adt_args[*position]).ok()?;
        }

        let lambda = self.split_lambda(split, positions)?;

        self.engine
            .unify(
                &InferTy::Var(split.fun),
                &InferTy::Opaque(Box::new(lambda.clone())),
            )
            .ok()?;

        Some(lambda)
    }

    /// The type constructor of a split: a lambda over the arguments the application captures,
    /// whose body is the data type with the arguments the split does not capture fixed.
    ///
    /// The captured positions are the positions the applied arguments stand at; the rest of
    /// the data type's arguments are the ones the constructor fixes, and they must be known.
    fn split_lambda(
        &self,
        split: &crate::engine::FlexibleSplit,
        positions: &[usize],
    ) -> Option<Ty> {
        let count = split.adt_args.len();
        let mut captured = positions.to_vec();
        captured.sort_unstable();
        let binders = captured.len();
        let kinds = self
            .data(&split.adt)
            .map(|shape| shape.parameter_kinds().to_vec())
            .unwrap_or_default();
        let mut args = Vec::with_capacity(count);
        let mut binder_kinds = Vec::with_capacity(binders);

        for index in 0..count {
            if let Some(at) = captured.iter().position(|captured| *captured == index) {
                // The `at`th applied argument is the binder, outermost first.
                args.push(Ty::Bound(mlkc_hir_def::BoundVar((binders - 1 - at) as u32)));
                binder_kinds.push(
                    kinds
                        .get(index)
                        .cloned()
                        .unwrap_or(mlkc_hir_def::Kind::Type),
                );
            } else {
                let ty = self.engine.zonk(&split.adt_args[index]);

                if ty.is_error() {
                    return None;
                }

                args.push(ty);
            }
        }

        let mut body = Ty::Adt {
            adt: split.adt.clone(),
            args,
        };

        for index in (0..binders).rev() {
            body = Ty::lam(binder_kinds[index].clone(), body);
        }

        Some(body)
    }

    /// The dictionary an entry fills a binder with, which the call supplies ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn bound_entry(
        &mut self,
        expr: ExprId,
        list: usize,
        entry: usize,
        lists: &mut DictionaryLists,
        goal: Option<&FlexibleGoal>,
    ) -> Evidence {
        lists.mark_used(list, entry);

        let Some(goal) = goal else {
            return Evidence::Error;
        };
        let name = lists.lists[list].entries[entry].name.clone();

        if self.entry_name(&name, expr).is_none() {
            self.report(TypeError::UnknownDictionaryEntry { name }, expr);

            return Evidence::Error;
        }

        let Some(found) = self.entry_head(expr, list, entry, lists, goal) else {
            let goal = self.displayed_goal(goal);

            self.report(TypeError::DictionaryEntryMismatch { name, goal }, expr);

            return Evidence::Error;
        };

        let evidence = self.entry_evidence(expr, found, lists);

        // The call wrote this goal into its `{}` list: the entry is the source, and a goal the
        // entry supplies through a superclass is a projection of it ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let source = if matches!(evidence, Evidence::Project { .. }) {
            GoalSource::Projection
        } else {
            GoalSource::Entry
        };

        self.record_goal(goal.clone(), source, &evidence);

        evidence
    }

    /// What an entry's name denotes: a binder of the enclosing declaration, or an impl
    /// ([ADR-0037]).
    ///
    /// A binder or a local impl of the enclosing body is nearer than any module entity of the
    /// same name, and wins ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn entry_name(&mut self, name: &Name, expr: ExprId) -> Option<EntryName> {
        if let Some(binder) = self.binder_names.iter().position(|binder| binder == name) {
            return Some(EntryName::Binder(binder));
        }

        if let Some(local) = self.local_impls.iter().find(|local| &local.name == name) {
            return Some(EntryName::LocalImpl(local.implementation));
        }

        self.entry_implementation(name, expr)
            .map(EntryName::Implementation)
    }

    /// What an entry names, where it supplies `goal` ([ADR-0037]).
    ///
    /// The head of the entry is matched, never searched: an entry is a choice. Its own braces
    /// are read only when the entry is chosen, so a goal that another entry supplies does not
    /// resolve the ones it does not pick.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn entry_head(
        &mut self,
        expr: ExprId,
        list: usize,
        entry: usize,
        lists: &DictionaryLists,
        goal: &FlexibleGoal,
    ) -> Option<EntryMatch> {
        let (name, type_args, nested) = {
            let entry = lists.lists.get(list)?.entries.get(entry)?;

            (entry.name.clone(), entry.type_args.clone(), entry.nested)
        };

        match self.entry_name(&name, expr)? {
            EntryName::Binder(binder) => {
                if !type_args.is_empty() {
                    return None;
                }

                self.binder_match(list, entry, binder, goal)
            },
            EntryName::LocalImpl(implementation) => {
                if !type_args.is_empty() {
                    return None;
                }

                self.local_impl_match(list, entry, implementation, goal)
            },
            EntryName::Implementation(implementation) => {
                self.implementation_match(
                    expr,
                    list,
                    entry,
                    nested,
                    &implementation,
                    &type_args,
                    goal,
                )
            },
        }
    }

    /// The entity an entry names, where the name denotes an impl ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn entry_implementation(&mut self, name: &Name, expr: ExprId) -> Option<EntityLoc<ImplLoc>> {
        // The name is anchored the way the lowering anchors a path: an entity of the module,
        // or an import of it, which the walk resolves ([ADR-0004]).
        //
        // [ADR-0004]: ../../docs/adr/0004-module-system.md
        let anchor = self.tree.scope().anchor(name, Namespace::Impl);

        if matches!(anchor, PathAnchor::Unresolved) {
            return None;
        }

        let path = PathData::ident(name.clone(), anchor);
        let (entity, errors) = self.resolver.entity_of(&path, Namespace::Impl);

        for error in errors {
            self.report(error, expr);
        }

        let entity = entity?;
        let implementation = ImplLoc::try_from(entity.item).ok()?;

        Some(EntityLoc {
            module: entity.module,
            item: implementation,
        })
    }

    /// The match of an entry that names a constraint binder ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn binder_match(
        &mut self,
        list: usize,
        entry: usize,
        binder: usize,
        goal: &FlexibleGoal,
    ) -> Option<EntryMatch> {
        let application = self.assumptions().get(binder)?.clone();
        let mut projection = None;

        if application.class() != &goal.class {
            // A binder offers the goal it names and the superclass projections of it
            // ([ADR-0037]).
            //
            // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
            let class = self
                .deps
                .types(application.class().module)
                .and_then(|types| types.class(application.class()))
                .cloned()?;
            let mut found = None;

            for (index, superclass) in class.superclasses().iter().enumerate() {
                if superclass.class() != &goal.class {
                    continue;
                }

                let args: Vec<Ty> = superclass
                    .args()
                    .iter()
                    .map(|arg| arg.substitute(class.parameters(), application.args()))
                    .collect();
                let expected: Vec<InferTy> = args.iter().map(InferTy::of).collect();

                if self.unify_pairs(&expected, &goal.args) {
                    found = Some((
                        index as u32,
                        ClassApplication::new(goal.class.clone(), args),
                    ));

                    break;
                }
            }

            projection = Some(found?);
        } else {
            let expected: Vec<InferTy> = application.args().iter().map(InferTy::of).collect();

            if !self.unify_pairs(&expected, &goal.args) {
                return None;
            }
        }

        Some(EntryMatch {
            list,
            entry,
            source: EntrySource::Assumption(binder),
            application,
            projection,
            context: Vec::new(),
            parameters: Vec::new(),
            nested: None,
        })
    }

    /// The match of an entry that names an impl declared in a `local` block ([ADR-0036]).
    ///
    /// The dictionary was built where the impl is declared, so the entry only matches the
    /// goal against the head: the context is part of that value, not something the use builds.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn local_impl_match(
        &mut self,
        list: usize,
        entry: usize,
        implementation: LocalImplId,
        goal: &FlexibleGoal,
    ) -> Option<EntryMatch> {
        let local = self
            .local_impls
            .iter()
            .find(|local| local.implementation == implementation)?
            .clone();

        if local.head.class() != &goal.class {
            return None;
        }

        let args: Vec<Ty> = goal.args.iter().map(|arg| self.engine.zonk(arg)).collect();
        crate::goal::match_arguments(
            local.head.args(),
            &args,
            crate::goal::PatternOwner::Local(implementation),
        )?;

        Some(EntryMatch {
            list,
            entry,
            source: EntrySource::LocalImpl(implementation),
            application: ClassApplication::new(goal.class.clone(), args),
            projection: None,
            context: Vec::new(),
            parameters: Vec::new(),
            nested: None,
        })
    }

    /// The match of an entry that names an impl ([ADR-0037]).
    ///
    /// The type arguments the entry writes instantiate a prefix of the impl's parameters, and
    /// the rest are read from the goal. An impl the entry names may be explicit: an entry is
    /// the only way to use one directly ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    #[expect(
        clippy::too_many_arguments,
        reason = "the match needs the entry, the impl, the goal, and where to report"
    )]
    fn implementation_match(
        &mut self,
        expr: ExprId,
        list: usize,
        entry: usize,
        nested: Option<usize>,
        implementation: &EntityLoc<ImplLoc>,
        type_args: &[TypeRef],
        goal: &FlexibleGoal,
    ) -> Option<EntryMatch> {
        let shape = self
            .deps
            .types(implementation.module)?
            .implementation(implementation)?
            .clone();
        let head = shape.head()?;
        let mut params = Vec::with_capacity(shape.parameters().len());

        for parameter in shape.parameters() {
            let Ty::Param(var) = parameter else {
                return None;
            };

            params.push(var.clone());
        }

        if type_args.len() > params.len() {
            self.report(
                TypeError::InstantiationArity {
                    expected: params.len(),
                    found: type_args.len(),
                },
                expr,
            );
        }

        if type_args.len() <= params.len() && matches!(type_args.last(), Some(TypeRef::Infer)) {
            self.report(TypeError::RedundantInference, expr);
        }

        let kinds = shape.parameter_kinds();
        let (outer, member) = self.owner_kinds();
        let fresh: Vec<InferTy> = params.iter().map(|_| self.engine.fresh_var()).collect();
        let mut fixed = Vec::with_capacity(type_args.len());

        for (index, arg) in type_args.iter().enumerate().take(params.len()) {
            // A `?` in the list is a variable of the kind the position declares ([ADR-0034]).
            //
            // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
            if matches!(arg, TypeRef::Infer) {
                fixed.push(self.engine.fresh_var());

                continue;
            }

            let (ty, found, errors) = self.resolver.argument_of_body(arg, &outer, &member);

            for error in errors {
                self.report(error, expr);
            }

            let expected = kinds.get(index).cloned().unwrap_or(Kind::Type);

            if found != expected {
                self.report(TypeError::KindMismatch { expected, found }, expr);
                fixed.push(self.engine.fresh_var());

                continue;
            }

            fixed.push(
                self.engine
                    .fill_holes(&InferTy::of(&self.normalize_given(ty))),
            );
        }

        let head_args: Vec<InferTy> = head
            .args()
            .iter()
            .map(|arg| {
                self.engine
                    .substitute_params(&InferTy::of(arg), &params, &fresh)
            })
            .collect();
        let class = head.class().clone();
        let mut projection = None;

        if class != goal.class {
            // The entry supplies a superclass projection of the impl it names ([ADR-0037]).
            //
            // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
            let shape = self
                .deps
                .types(class.module)
                .and_then(|types| types.class(&class))?
                .clone();
            let class_params: Vec<TypeVarId> = shape
                .parameters()
                .iter()
                .filter_map(|parameter| {
                    match parameter {
                        Ty::Param(var) => Some(var.clone()),
                        _ => None,
                    }
                })
                .collect();

            if class_params.len() != shape.parameters().len() {
                return None;
            }

            let mut found = None;

            for (index, superclass) in shape.superclasses().iter().enumerate() {
                if superclass.class() != &goal.class {
                    continue;
                }

                let args: Vec<InferTy> = superclass
                    .args()
                    .iter()
                    .map(|arg| {
                        self.engine
                            .substitute_params(&InferTy::of(arg), &class_params, &head_args)
                    })
                    .collect();

                if self.unify_pairs(&args, &goal.args) && self.unify_fixed(&fresh, &fixed) {
                    let projected = self.rigid_goal(goal)?;

                    found = Some((index as u32, projected));

                    break;
                }
            }

            projection = Some(found?);
        } else if !(self.unify_pairs(&head_args, &goal.args) && self.unify_fixed(&fresh, &fixed)) {
            return None;
        }

        // The dictionary is built only when the impl's parameters are known.
        if fresh.iter().any(|fresh| self.engine.has_var(fresh)) {
            return None;
        }

        let args: Vec<Ty> = fresh.iter().map(|fresh| self.engine.zonk(fresh)).collect();
        let application_args: Vec<Ty> = head
            .args()
            .iter()
            .map(|arg| arg.substitute(shape.parameters(), &args))
            .collect();
        let bindings: Vec<(TypeVarId, Ty)> = params.into_iter().zip(args.iter().cloned()).collect();
        let application = ClassApplication::new(class, application_args);
        let context = shape
            .constraints()
            .iter()
            .map(|context| crate::goal::substitute_application(context, &bindings))
            .collect();

        Some(EntryMatch {
            list,
            entry,
            source: EntrySource::Implementation(implementation.clone()),
            application,
            projection,
            context,
            parameters: args,
            nested,
        })
    }

    /// Unifies two applications of one class, atomically: a failed match binds nothing.
    fn unify_pairs(&mut self, expected: &[InferTy], found: &[InferTy]) -> bool {
        if expected.len() != found.len() {
            return false;
        }

        let mut engine = self.engine.clone();

        for (expected, found) in expected.iter().zip(found) {
            if engine.unify(expected, found).is_err() {
                return false;
            }
        }

        self.engine = engine;

        true
    }

    /// Unifies the explicit type arguments of an entry with the impl's parameters.
    fn unify_fixed(&mut self, fresh: &[InferTy], fixed: &[InferTy]) -> bool {
        self.unify_pairs(&fresh[..fixed.len()], fixed)
    }

    /// The evidence of a chosen entry: its context is discharged in its own braces, and the
    /// superclasses of its class are chosen where the impl is declared ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn entry_evidence(
        &mut self,
        expr: ExprId,
        found: EntryMatch,
        lists: &mut DictionaryLists,
    ) -> Evidence {
        if lists.visiting.iter().any(|(list, entry, application)| {
            *list == found.list && *entry == found.entry && application == &found.application
        }) {
            self.report(
                TypeError::DictionaryEntryCycle {
                    goal: found.application.clone(),
                },
                expr,
            );

            return Evidence::Error;
        }

        let base_class = found.application.class().clone();
        let base = match found.source {
            EntrySource::Assumption(index) => Evidence::Assumption(index),
            EntrySource::LocalImpl(implementation) => Evidence::LocalImpl(implementation),
            EntrySource::Implementation(implementation) => {
                let shape = self
                    .deps
                    .types(implementation.module)
                    .and_then(|types| types.implementation(&implementation))
                    .cloned();
                let mut context = Vec::with_capacity(found.context.len());
                let list = found.nested.or(Some(found.list));

                lists
                    .visiting
                    .push((found.list, found.entry, found.application.clone()));

                // The entry being built is no source for its own context: an omitted binder
                // falls through to the enclosing lists and to search, while a cycle a written
                // entry makes is still reported below ([ADR-0037]).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                let exclude = (found.list, found.entry);

                for goal in &found.context {
                    match self.solve_goal_in_lists(expr, goal, list, lists, Some(exclude)) {
                        Some(evidence) => context.push(evidence),
                        None => context.push(Evidence::Error),
                    }
                }

                lists.visiting.pop();

                // An alias is the dictionary its entry names, at the parameters the entry
                // fixed: the context just resolved is what the template's assumptions read
                // ([ADR-0036]).
                //
                // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                if let Some(alias) = shape.as_ref().and_then(|shape| shape.alias()) {
                    let parameters = shape
                        .as_ref()
                        .map(|shape| shape.parameters().to_vec())
                        .unwrap_or_default();

                    alias.evidence(&parameters, &found.parameters, &context)
                } else {
                    let mut superclasses = Vec::new();

                    if let Some(class) = self
                        .deps
                        .types(found.application.class().module)
                        .and_then(|types| types.class(found.application.class()))
                        .cloned()
                    {
                        let solver = crate::goal::Solver::new(
                            self.deps,
                            implementation.module,
                            &found.context,
                        );

                        for superclass in class.superclasses() {
                            let args: Vec<Ty> = superclass
                                .args()
                                .iter()
                                .map(|arg| {
                                    arg.substitute(class.parameters(), found.application.args())
                                })
                                .collect();
                            let goal = ClassApplication::new(superclass.class().clone(), args);

                            match solver.solve(&goal) {
                                crate::goal::GoalResult::Solved(evidence) => {
                                    superclasses.push(evidence);
                                },
                                crate::goal::GoalResult::Unsatisfied { explicit, dropped } => {
                                    self.report(
                                        TypeError::UnsatisfiedConstraint {
                                            goal: goal.clone(),
                                            explicit: explicit
                                                .into_iter()
                                                .map(|entity| entity.item)
                                                .collect(),
                                            dropped: dropped_candidates(dropped),
                                        },
                                        expr,
                                    );

                                    superclasses.push(Evidence::Error);
                                },
                                crate::goal::GoalResult::Ambiguous {
                                    implementations,
                                    locals,
                                    binders,
                                } => {
                                    self.report(
                                        TypeError::AmbiguousConstraint {
                                            goal: goal.clone(),
                                            implementations: implementations
                                                .into_iter()
                                                .map(|entity| entity.item)
                                                .collect(),
                                            locals,
                                            binders,
                                        },
                                        expr,
                                    );

                                    superclasses.push(Evidence::Error);
                                },
                                crate::goal::GoalResult::Deferred => {
                                    self.report(TypeError::DictionaryEntryCycle { goal }, expr);

                                    superclasses.push(Evidence::Error);
                                },
                            }
                        }
                    }

                    Evidence::Impl {
                        implementation,
                        goal: found.application,
                        context,
                        superclasses,
                    }
                }
            },
        };

        match found.projection {
            None => base,
            Some((index, projected)) => {
                Evidence::Project {
                    evidence: Box::new(base),
                    base: base_class,
                    class: projected.class().clone(),
                    args: projected.args().to_vec(),
                    index,
                }
            },
        }
    }

    /// A goal discharged by the entries of `list` and of the lists that enclose it, and then
    /// by search ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn solve_goal_in_lists(
        &mut self,
        expr: ExprId,
        goal: &ClassApplication,
        list: Option<usize>,
        lists: &mut DictionaryLists,
        exclude: Option<(usize, usize)>,
    ) -> Option<Evidence> {
        let flexible = FlexibleGoal {
            class: goal.class().clone(),
            args: goal.args().iter().map(InferTy::of).collect(),
        };
        let mut at = list;

        while let Some(list_id) = at {
            let count = lists.lists[list_id].entries.len();
            let mut matched = Vec::new();

            for entry in 0..count {
                if exclude == Some((list_id, entry)) {
                    continue;
                }

                if let Some(found) = self.entry_head(expr, list_id, entry, lists, &flexible) {
                    matched.push(found);
                }
            }

            match matched.len() {
                0 => {},
                1 => {
                    let found = matched
                        .pop()
                        .unwrap_or_else(|| unreachable!("a list of one match holds one match"));

                    lists.mark_used(found.list, found.entry);

                    return Some(self.entry_evidence(expr, found, lists));
                },
                _ => {
                    let names: Vec<Name> = matched
                        .iter()
                        .map(|found| {
                            lists.mark_used(found.list, found.entry);

                            lists.lists[found.list].entries[found.entry].name.clone()
                        })
                        .collect();

                    self.report(
                        TypeError::AmbiguousDictionaryEntry {
                            goal: goal.clone(),
                            names,
                        },
                        expr,
                    );

                    return None;
                },
            }

            at = lists.lists[list_id].parent;
        }

        let assumptions = self.assumptions();
        let solver = crate::goal::Solver::new(self.deps, self.owner.module(), &assumptions)
            .with_locals(&self.local_impls);

        match solver.solve(goal) {
            crate::goal::GoalResult::Solved(evidence) => Some(evidence),
            crate::goal::GoalResult::Unsatisfied { explicit, dropped } => {
                self.report(
                    TypeError::UnsatisfiedConstraint {
                        goal: goal.clone(),
                        explicit: explicit.into_iter().map(|entity| entity.item).collect(),
                        dropped: dropped_candidates(dropped),
                    },
                    expr,
                );

                None
            },
            crate::goal::GoalResult::Ambiguous {
                implementations,
                locals,
                binders,
            } => {
                self.report(
                    TypeError::AmbiguousConstraint {
                        goal: goal.clone(),
                        implementations: implementations
                            .into_iter()
                            .map(|entity| entity.item)
                            .collect(),
                        locals,
                        binders,
                    },
                    expr,
                );

                None
            },
            crate::goal::GoalResult::Deferred => {
                self.report(TypeError::DictionaryEntryCycle { goal: goal.clone() }, expr);

                None
            },
        }
    }

    /// The types of the methods of the classes the body's binders are for, by name.
    ///
    /// It is what a path the resolver answers for a member reads, which the check records
    /// before the resolver is asked ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn binder_member_names(&self) -> FxHashMap<Name, Ty> {
        let mut members = FxHashMap::default();

        for application in self.assumptions() {
            let Some(types) = self.deps.types(application.class().module) else {
                continue;
            };
            let Some(class) = types.class(application.class()) else {
                continue;
            };

            for method in class.methods() {
                members
                    .entry(method.member().name.clone())
                    .or_insert_with(|| {
                        normalize_type(
                            self.deps,
                            &self.givens,
                            method
                                .ty()
                                .substitute(class.parameters(), application.args()),
                        )
                    });
            }
        }

        members
    }

    /// The method `name` of the class binder `binder` holds, with the type the binder's
    /// application gives it ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn binder_member(
        &self,
        binder: usize,
        name: &Name,
    ) -> Option<(mlkc_hir_def::MemberLoc, Ty, Option<u32>)> {
        let applications = self.assumptions();
        let application = applications.get(binder)?;
        let types = self.deps.types(application.class().module)?;
        let class = types.class(application.class())?;

        if let Some(method) = class
            .methods()
            .iter()
            .find(|method| &method.member().name == name)
        {
            let ty = method
                .ty()
                .substitute(class.parameters(), application.args());
            let ty = normalize_type(self.deps, &self.givens, ty);

            return Some((method.member().clone(), ty, None));
        }

        // A method of a direct superclass resolves under the subclass's constraint, through the
        // superclass dictionary the subclass dictionary carries ([ADR-0036]).
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        for (index, superclass) in class.superclasses().iter().enumerate() {
            let args: Vec<Ty> = superclass
                .args()
                .iter()
                .map(|arg| arg.substitute(class.parameters(), application.args()))
                .collect();
            let superclass = ClassApplication::new(superclass.class().clone(), args);
            let Some(super_types) = self.deps.types(superclass.class().module) else {
                continue;
            };
            let Some(super_shape) = super_types.class(superclass.class()) else {
                continue;
            };
            let Some(method) = super_shape
                .methods()
                .iter()
                .find(|method| &method.member().name == name)
            else {
                continue;
            };
            let ty = method
                .ty()
                .substitute(super_shape.parameters(), superclass.args());

            return Some((method.member().clone(), ty, Some(index as u32)));
        }

        None
    }

    /// The type of a call of a class's method written through the class ([ADR-0037] §10.1).
    ///
    /// The root of the path is the class and the one segment is its method, or the method of a
    /// direct superclass. The class is instantiated at fresh variables, which the call's
    /// arguments and the dictionary it writes first fix; the rest of its `{}` list fills the
    /// method's own constraints. A path that is not rooted at a class is not this form at all,
    /// and is left to the resolver.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn class_call(&mut self, expr: ExprId, path: &PathData, position: Position) -> Option<InferTy> {
        let name = path.root.name()?;
        let anchor = self.resolver.anchor(name, Namespace::Class);

        if matches!(anchor, PathAnchor::Unresolved | PathAnchor::Project(_)) {
            return None;
        }

        let root = PathData::ident(name.clone(), anchor);
        let (entity, _) = self.resolver.entity_of(&root, Namespace::Class);
        let entity = entity?;
        let Ok(class_item) = ClassLoc::try_from(entity.item.clone()) else {
            return None;
        };
        let class = EntityLoc {
            module: entity.module,
            item: class_item,
        };
        let shape = self.deps.types(class.module)?.class(&class)?.clone();
        let name = &path.segments[0].name;
        let mut found: Option<(mlkc_hir_def::MemberLoc, Option<u32>, Ty)> = None;

        if let Some(method) = shape
            .methods()
            .iter()
            .find(|method| &method.member().name == name)
        {
            found = Some((method.member().clone(), None, method.ty().clone()));
        } else {
            // A method of a direct superclass is written after the subclass and dispatched
            // through the superclass dictionary the subclass dictionary carries ([ADR-0036]).
            //
            // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
            for (index, superclass) in shape.superclasses().iter().enumerate() {
                let args: Vec<Ty> = superclass.args().to_vec();
                let super_class = superclass.class().clone();
                let Some(super_shape) = self
                    .deps
                    .types(super_class.module)
                    .and_then(|types| types.class(&super_class))
                    .cloned()
                else {
                    continue;
                };
                let Some(method) = super_shape
                    .methods()
                    .iter()
                    .find(|method| &method.member().name == name)
                else {
                    continue;
                };
                let ty = method.ty().substitute(super_shape.parameters(), &args);

                found = Some((method.member().clone(), Some(index as u32), ty));

                break;
            }
        }

        let (member, superclass, declared) = found?;

        // `C::m` is not a value: `fn(x) => C::m(x)` is how a value of the method is written
        // ([ADR-0037] §10.1).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        if position == Position::Value {
            self.report(TypeError::NotAValue { name: name.clone() }, expr);

            return Some(InferTy::Error);
        }

        let constraints = self
            .deps
            .types(class.module)
            .and_then(|types| types.member_constraints(&member))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let names = self
            .deps
            .types(class.module)
            .and_then(|types| types.member_constraint_names(&member))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let equations = self
            .deps
            .types(class.module)
            .and_then(|types| types.member_constraint_equations(&member))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let (ty, mut params, mut fresh) = self.engine.instantiate_owned_with(
            &InferTy::of(&declared),
            &mlkc_hir_def::TypeVarOwner::Entity(EntityLoc::from(class.clone())),
            &constraints,
        );
        let class_fresh = fresh.clone();

        // The method's own parameters are what the call's `[]` list instantiates; the class
        // parameters are the dictionary's ([ADR-0034] §3.6, [ADR-0037] §10.1).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let own_kinds = self.member_kinds(&member);
        let own_owner = mlkc_hir_def::TypeVarOwner::Member(member.clone());
        let own_params: Vec<TypeVarId> = (0..own_kinds.len())
            .map(|index| {
                TypeVarId {
                    owner: own_owner.clone(),
                    index: index as u32,
                }
            })
            .collect();
        let own_fresh = self.instantiate_written(&own_kinds, &path.segments[0].args, expr);
        let ty = self.engine.substitute_params(&ty, &own_params, &own_fresh);
        params.extend(own_params);
        fresh.extend(own_fresh);

        let goals = std::iter::once(Some(FlexibleGoal {
            class: class.clone(),
            args: class_fresh.clone(),
        }))
        .chain(
            constraints
                .iter()
                .map(|constraint| self.flexible_goal_at(constraint, &params, &fresh)),
        )
        .collect();

        self.dictionary_methods
            .insert(expr, PendingDictionaryMethod {
                class,
                member,
                superclass,
                args: class_fresh,
                dictionary: 0,
                goals,
                names,
                constraints,
                equations,
                params,
                fresh,
            });

        Some(ty)
    }

    /// The constraints the enclosing function or impl binds, which discharge a goal by name.
    fn assumptions(&self) -> Vec<ClassApplication> {
        let mut assumptions = match self.deps.types(self.owner.module()) {
            Some(types) => {
                match &self.owner.item {
                    BodyLoc::Function(loc) => {
                        types
                            .constraints(&EntityLoc {
                                module: self.owner.module(),
                                item: ItemLoc::Function(loc.clone()),
                            })
                            .map(<[_]>::to_vec)
                            .unwrap_or_default()
                    },
                    BodyLoc::Const(_) => Vec::new(),
                    BodyLoc::Member(member) => types.member_assumptions(member),
                }
            },
            None => Vec::new(),
        };

        assumptions.extend(self.local_assumptions.iter().cloned());

        assumptions
    }

    /// The type of the expression a call calls.
    ///
    /// A path is read as a callee: a function the name denotes is what the call calls, and not
    /// a mistake. Any other expression is a value like any other.
    fn callee_value(&mut self, expr: ExprId) -> InferTy {
        let Expr::Path(path) = self.body[expr].clone() else {
            return self.infer(expr);
        };

        let ty = self.value_path(expr, path, Position::Callee);
        self.record_expr(expr, ty.clone());

        ty
    }

    /// The parameters and the result of a value that is called, invented where the value is a
    /// variable.
    fn function_of(
        &mut self,
        callee: ExprId,
        ty: InferTy,
        arity: usize,
    ) -> (Vec<InferTy>, InferTy) {
        match self.engine.repr(&ty) {
            InferTy::Fn { params, ret } => {
                if params.len() != arity {
                    self.report(
                        TypeError::ArgumentCount {
                            expected: params.len(),
                            found: arity,
                        },
                        callee,
                    );
                }

                (params, *ret)
            },
            // A mistake reported once and does not cascade.
            InferTy::Error => (Vec::new(), InferTy::Error),
            // A variable is called: it is a function of the arguments it is given.
            InferTy::Var(var) => {
                let params: Vec<InferTy> = (0..arity).map(|_| self.engine.fresh_var()).collect();
                let ret = self.engine.fresh_var();
                let function = InferTy::Fn {
                    params: params.clone(),
                    ret: Box::new(ret.clone()),
                };

                // A fresh variable unified with a function of fresh variables cannot fail.
                let _ = self.engine.unify(&InferTy::Var(var), &function);

                (params, ret)
            },
            other => {
                let found = self.engine.zonk(&other);
                self.report(TypeError::NotCallable { found }, callee);

                (Vec::new(), InferTy::Error)
            },
        }
    }

    /// The type of a binary operation.
    ///
    /// Every operator of the language is a rule of the check for now: arithmetic and ordering
    /// are over `Int`, equality compares two values of one type, and `&&` and `||` are over
    /// `Bool`. When `impl`s arrive, the rules become the types of the `impl`s, and no type
    /// changes.
    fn binary(&mut self, expr: ExprId, lhs: ExprId, op: BinaryOp, rhs: ExprId) -> InferTy {
        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                let int = self.builtin(Builtin::Int);
                self.check(lhs, &int);
                self.check(rhs, &int);

                int
            },
            BinaryOp::Eq | BinaryOp::Ne => {
                let lhs_ty = self.infer(lhs);
                self.check(rhs, &lhs_ty);
                self.equality(expr, rhs, &lhs_ty);
                self.builtin(Builtin::Boolean)
            },
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let int = self.builtin(Builtin::Int);
                self.check(lhs, &int);
                self.check(rhs, &int);
                self.builtin(Builtin::Boolean)
            },
            BinaryOp::And | BinaryOp::Or => {
                let boolean = self.builtin(Builtin::Boolean);
                self.check(lhs, &boolean);
                self.check(rhs, &boolean);

                boolean
            },
        }
    }

    /// The type of a prefix sign: a sign applies to an `Int` and is an `Int`.
    fn unary(&mut self, _op: UnaryOp, operand: ExprId) -> InferTy {
        let int = self.builtin(Builtin::Int);
        self.check(operand, &int);

        int
    }

    /// Reports equality over a type the language has no equality for yet.
    ///
    /// Equality is over `Int`, `Bool`, and `String` for now, and the standard library's `Eq`
    /// impls use the operator. A mistake absorbs the report: the mistake was reported where it
    /// was made, and one expression is one mistake.
    ///
    /// [ADR-0019]: ../../docs/adr/0019-mir.md
    fn equality(&mut self, expr: ExprId, rhs: ExprId, ty: &InferTy) {
        // The right side is the error type when it did not check against the left one, and the
        // mismatch it reported is the mistake here.
        if matches!(self.expr_types.get(&rhs), Some(InferTy::Error)) {
            return;
        }

        let represented = self.engine.repr(ty);

        let supported = match &represented {
            InferTy::Error | InferTy::Var(_) => return,
            InferTy::Adt { adt, args } => {
                args.is_empty()
                    && (adt.is(self.deps.builtins().int())
                        || adt.is(self.deps.builtins().boolean())
                        || adt.is(self.deps.builtins().string()))
            },
            InferTy::Fn { .. }
            | InferTy::Param(_)
            | InferTy::Bound(_)
            | InferTy::Lam { .. }
            | InferTy::App { .. }
            | InferTy::Opaque(_) => false,
        };

        if !supported {
            let ty = self.engine.zonk(&represented);
            self.report(TypeError::NoEquality { ty }, expr);
        }
    }

    /// The type of an `if`: every condition is a `Bool`, and every branch is a value of the
    /// type of the expression.
    ///
    /// Nothing fixes the type here, so the branch the first condition selects is what the arms
    /// after it are checked against: the first branch is the one a reader reads first, and
    /// a mistake is reported at the branch that is one. An `if` without an `else` selects no
    /// value: its arms are `Unit`, and so it is.
    fn if_expr(
        &mut self,
        cond: ExprId,
        then_: ExprId,
        arms: &[IfArm],
        otherwise: Option<ExprId>,
    ) -> InferTy {
        let boolean = self.builtin(Builtin::Boolean);
        self.check(cond, &boolean);

        let Some(otherwise) = otherwise else {
            let unit = self.builtin(Builtin::Unit);
            self.check(then_, &unit);

            for arm in arms {
                self.check(arm.cond, &boolean);
                self.check(arm.body, &unit);
            }

            return unit;
        };

        let ty = self.infer(then_);

        for arm in arms {
            self.check(arm.cond, &boolean);
            self.check(arm.body, &ty);
        }

        self.check(otherwise, &ty);

        ty
    }

    /// The type of a `let`: the right side is inferred, generalized, and bound to the pattern,
    /// and the type of the expression is the type of its body.
    fn let_binding(&mut self, pat: PatId, init: ExprId, body: ExprId) -> InferTy {
        self.engine.enter();
        let init_ty = self.infer(init);
        self.engine.leave();

        let scheme = self.engine.generalize(&init_ty);
        self.bind_irrefutable(pat, &scheme);

        self.infer(body)
    }

    /// The type of a lambda: its parameters, and the type of its body.
    ///
    /// A parameter that writes a type takes it, and one that writes none takes a variable the
    /// body works out. The parameters are bound in a level of their own, and are monomorphic
    /// inside the body: a lambda is the signature of what it computes, and a signature is one
    /// type. What the body leaves unresolved is a variable of the lambda's own level, and the
    /// `let` the lambda is bound in is what generalizes it, if the lambda is bound at all.
    ///
    /// What the lambda captures is not read here: the HIR holds the bindings its body reads,
    /// and the type of a lambda says nothing about the environment it carries ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    fn lambda(&mut self, params: &[LambdaParam], body: ExprId) -> InferTy {
        self.engine.enter();

        let mut types = Vec::with_capacity(params.len());

        for param in params {
            let ty = self.parameter_type(param);

            self.bind_irrefutable(param.pat, &Scheme {
                ty: ty.clone(),
                params: Vec::new(),
            });

            types.push(ty);
        }

        let ret = self.infer(body);
        self.engine.leave();

        InferTy::Fn {
            params: types,
            ret: Box::new(ret),
        }
    }

    /// Records the parameters of a data type a `local` block declares, before its fields are
    /// resolved.
    ///
    /// A field may name the data type itself or a data type the same block declares later, so
    /// the first pass publishes what every name of the block denotes --- the id and the arity
    /// --- and the second pass fills the fields ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn declare_local_data_header(&mut self, id: LocalAdtId) {
        if self.resolver.local_data(id).is_some() {
            return;
        }

        let data = self.body[id].clone();
        let owner = TypeVarOwner::Local(LocalDefId::Data(id));
        let parameters: Vec<Ty> = data
            .parameters
            .iter()
            .enumerate()
            .map(|(index, _)| {
                Ty::Param(TypeVarId {
                    owner: owner.clone(),
                    index: index as u32,
                })
            })
            .collect();
        let kinds: Vec<mlkc_hir_def::Kind> = data
            .parameters
            .iter()
            .map(|parameter| parameter.kind.clone())
            .collect();

        self.resolver.declare_local_data(
            id,
            DataTypes::new(
                AdtRef::Local(id),
                parameters,
                Vec::new(),
                Vec::new(),
                false,
                false,
                false,
            )
            .with_parameter_kinds(kinds),
        );
    }

    /// Resolves the fields of a data type a `local` block declares, now that every data type of
    /// the body has a shape ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn declare_local_data_fields(&mut self, expr: ExprId, id: LocalAdtId) {
        let data = self.body[id].clone();
        let owner = TypeVarOwner::Local(LocalDefId::Data(id));
        let parameters: Vec<Ty> = data
            .parameters
            .iter()
            .enumerate()
            .map(|(index, _)| {
                Ty::Param(TypeVarId {
                    owner: owner.clone(),
                    index: index as u32,
                })
            })
            .collect();
        let kinds: Vec<mlkc_hir_def::Kind> = data
            .parameters
            .iter()
            .map(|parameter| parameter.kind.clone())
            .collect();

        let mut header = Vec::with_capacity(data.fields.len());

        for field in &data.fields {
            let (ty, errors) = self.resolver.type_of_in(&field.ty, &kinds);

            for error in errors {
                self.report(error, expr);
            }

            header.push(mlkc_hir_ty::FieldType {
                label: field.label.clone(),
                ty,
            });
        }

        let mut constructors = Vec::with_capacity(data.constructors.len());

        for constructor in &data.constructors {
            let mut fields = Vec::with_capacity(constructor.fields.len());

            for field in &constructor.fields {
                let (ty, errors) = self.resolver.type_of_in(&field.ty, &kinds);

                for error in errors {
                    self.report(error, expr);
                }

                fields.push(mlkc_hir_ty::FieldType {
                    label: field.label.clone(),
                    ty,
                });
            }

            constructors.push(mlkc_hir_ty::ConstructorType {
                name: constructor.name.clone(),
                visibility: constructor.visibility,
                fields,
                primary: constructor.primary,
            });
        }

        self.resolver.declare_local_data(
            id,
            DataTypes::new(
                AdtRef::Local(id),
                parameters,
                header,
                constructors,
                false,
                false,
                false,
            )
            .with_parameter_kinds(kinds),
        );
    }

    /// The type of a `local`: the functions it declares, and the expression their names are
    /// visible in.
    ///
    /// A function declared inside a body is checked with it: the patterns of its parameters are
    /// bound to the types its signature writes, and its root is checked against the type of its
    /// result. What a call of it reads is the type of the function, which is recorded with the
    /// entities declared inside the body ([`CheckedBody::local_types`]).
    ///
    /// The signatures are read before any body: the items see one another, and a call of an item
    /// written after the caller is answered by the signature of it.
    fn local_expr(&mut self, expr: ExprId, items: &[LocalDefId], body: ExprId) -> InferTy {
        let mut declared = Vec::new();
        let mut impls = Vec::new();

        // The shapes of the data types of the block are built first: a function's signature,
        // an impl's head, and the field types of the data types themselves may name them, and
        // the names the lowering anchored are the ids the shapes are read by ([ADR-0035]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        let datas: Vec<LocalAdtId> = items
            .iter()
            .filter_map(|item| {
                match item {
                    LocalDefId::Data(id) => Some(*id),
                    _ => None,
                }
            })
            .collect();

        for id in &datas {
            self.declare_local_data_header(*id);
        }

        for id in &datas {
            self.declare_local_data_fields(expr, *id);
        }

        for item in items {
            match item {
                LocalDefId::Function(id) => declared.push(self.local_function(expr, *id)),
                LocalDefId::Impl(id) => impls.push(*id),
                LocalDefId::Data(_) | LocalDefId::Const(_) => {},
            }
        }

        // The impls are checked first: a function of the same block may discharge a goal with
        // one, and an impl's members may use the other impls of the block ([ADR-0036]). The
        // context namespace is lexical and forbids shadowing: a name may not hide a binder or
        // an impl of an enclosing scope, and two impls of one block may not share a name.
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        let impls_mark = self.local_impls.len();
        let names_mark = self.binder_names.len();
        let mut seen: Vec<Name> = Vec::new();

        for item in items {
            let LocalDefId::Impl(id) = item else {
                continue;
            };
            let name = self.body[*id].name.clone();
            let shadows = self.binder_names.contains(&name)
                || self
                    .local_impls
                    .iter()
                    .any(|implementation| implementation.name == name)
                || seen.contains(&name);

            if shadows {
                self.report(TypeError::LocalNameShadowed { name: name.clone() }, expr);
            }

            seen.push(name);
        }

        for id in impls {
            let Some(checked) = self.local_impl(expr, id, &datas) else {
                continue;
            };

            self.local_impls_checked.insert(id, checked);
        }

        for function in &declared {
            let params: Vec<InferTy> = function.params.iter().map(|(_, ty)| ty.clone()).collect();
            let fn_ty = InferTy::Fn {
                params,
                ret: Box::new(function.ret.clone()),
            };

            self.local_types
                .insert(LocalDefId::Function(function.id), fn_ty);
        }

        for function in declared {
            for (pat, ty) in function.params {
                self.bind_irrefutable(pat, &Scheme {
                    ty,
                    params: Vec::new(),
                });
            }

            if let Some(root) = self.body.local_function_root(function.id) {
                self.check(root, &function.ret);
            }
        }

        let result = self.infer(body);

        // The block is the whole visibility of the data types it declares: a value whose type
        // names one cannot be what the block gives back, because nothing outside the block can
        // name the type a reader of the value would have ([ADR-0035]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        let escaped = self.engine.zonk(&result);

        if let Some(id) = first_local(&escaped, &datas) {
            let data = self.body[id].name.clone();

            self.report(TypeError::LocalDataEscapes { data }, expr);
        }

        self.local_impls.truncate(impls_mark);
        self.binder_names.truncate(names_mark);

        result
    }

    /// Checks one impl declared in a `local` block, and records what a dictionary of it needs
    /// ([ADR-0036], [ADR-0037]).
    ///
    /// The head names a class over the impl's own parameters; the context is discharged in the
    /// scopes the block is inside, and the members are checked against the types the class
    /// declares at the head. The impl becomes a layer of the scopes that follow it, and its
    /// dictionary is built where it is declared.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn local_impl(
        &mut self,
        place: ExprId,
        id: LocalImplId,
        datas: &[LocalAdtId],
    ) -> Option<mlkc_hir_ty::CheckedLocalImpl> {
        let data = self.body[id].clone();
        let (parameters, parameter_kinds) = crate::signatures::parameters_of(
            TypeVarOwner::Local(LocalDefId::Impl(id)),
            &data.parameters,
        );
        let (head, mut errors) = self
            .resolver
            .class_application(&data.head, &parameter_kinds, &[]);

        for error in errors.drain(..) {
            self.report(error, place);
        }

        let head = head?;
        let class = head.class().clone();
        let class_shape = self
            .deps
            .types(class.module)
            .and_then(|types| types.class(&class))
            .cloned()?;

        // A local impl of an associated-type class needs a head sealed to the body, which
        // only a local data type of the same block gives: a type parameter or a module type
        // could be instantiated to a type whose public impl has a different equation
        // ([ADR-0036]).
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        let sealed = head
            .args()
            .iter()
            .any(|arg| first_local(arg, datas).is_some());

        if !class_shape.associates().is_empty() && !sealed {
            self.report(
                TypeError::LocalImplOfAssociatedClass {
                    implementation: data.name.clone(),
                },
                place,
            );

            return None;
        }

        let mut constraints = Vec::with_capacity(data.constraints.binders.len());

        for binder in &data.constraints.binders {
            let (application, mut errors) =
                self.resolver
                    .class_application(&binder.ty, &parameter_kinds, &[]);

            for error in errors.drain(..) {
                self.report(error, place);
            }

            if let Some(application) = application {
                constraints.push(application);
            }
        }

        let mut pending: Vec<PendingEquation> = Vec::new();

        for associate in &data.associates {
            let Some(class_assoc) = class_shape
                .associates()
                .iter()
                .find(|candidate| candidate.assoc().item.name == associate.name)
            else {
                self.report(
                    TypeError::LocalImplAssocNotInClass {
                        implementation: data.name.clone(),
                        member: associate.name.clone(),
                    },
                    place,
                );

                continue;
            };

            let Some(ty) = &associate.ty else {
                self.report(
                    TypeError::LocalImplAssocWithoutEquation {
                        implementation: data.name.clone(),
                        member: associate.name.clone(),
                    },
                    place,
                );

                continue;
            };

            if class_assoc.parameters().len() != associate.parameters.len() {
                continue;
            }

            let owner = TypeVarOwner::LocalMember(LocalMemberId::new(id, associate.index));
            let (own_parameters, own_kinds) =
                crate::signatures::parameters_of(owner, &associate.parameters);
            let (resolved, mut errors) =
                self.resolver
                    .type_of_member(ty, &parameter_kinds, &own_kinds);

            for error in errors.drain(..) {
                self.report(error, place);
            }

            pending.push((
                class_assoc.assoc().clone(),
                own_parameters,
                own_kinds,
                resolved,
            ));
        }

        // The equations apply to the signatures and the bodies of the impl's own members,
        // before the impl is a layer of the block: a member writes the type a projection of
        // the impl reduces to ([ADR-0036]).
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        let mut application = crate::goal::LocalImplApplication {
            implementation: id,
            name: data.name.clone(),
            head: head.clone(),
            parameters: parameters.clone(),
            constraints: constraints.clone(),
            equations: Vec::new(),
        };
        let saved_self = self.local_impl_self.take();
        self.local_impl_self = Some(application.clone());

        let mut equations: Vec<mlkc_hir_ty::AssocEquation> = Vec::with_capacity(pending.len());

        for (assoc, own_parameters, own_kinds, resolved) in pending {
            equations.push(mlkc_hir_ty::AssocEquation::new(
                assoc,
                own_parameters,
                own_kinds,
                self.normalize_given(resolved),
            ));
        }

        application.equations.clone_from(&equations);
        self.local_impl_self = Some(application);

        let mut members = FxHashMap::default();
        let mut provided: Vec<(LocalMemberId, Name)> = Vec::new();
        let mut bodies = Vec::new();

        for member in &data.members {
            let member_id = LocalMemberId::new(id, member.index);
            let (member_params, member_kinds) = crate::signatures::parameters_of(
                TypeVarOwner::LocalMember(member_id),
                &member.parameters,
            );
            let _ = &member_params;
            let mut params = Vec::with_capacity(member.signature.params.len());

            for (index, param) in member.signature.params.iter().enumerate() {
                let Some(ty) = param.ty.as_ref().filter(|ty| !matches!(ty, TypeRef::Infer)) else {
                    self.report(
                        TypeError::LocalMemberMissingType {
                            implementation: data.name.clone(),
                            member: member.name.clone(),
                            parameter: Some(index),
                        },
                        place,
                    );
                    params.push(Ty::Error);

                    continue;
                };
                let (resolved, mut errors) =
                    self.resolver
                        .type_of_member(ty, &parameter_kinds, &member_kinds);

                for error in errors.drain(..) {
                    self.report(error, place);
                }

                params.push(self.normalize_given(resolved));
            }

            let ret = match member.signature.ret.as_ref() {
                Some(ty) if !matches!(ty, TypeRef::Infer) => {
                    let (resolved, mut errors) =
                        self.resolver
                            .type_of_member(ty, &parameter_kinds, &member_kinds);

                    for error in errors.drain(..) {
                        self.report(error, place);
                    }

                    self.normalize_given(resolved)
                },
                _ => {
                    self.report(
                        TypeError::LocalMemberMissingType {
                            implementation: data.name.clone(),
                            member: member.name.clone(),
                            parameter: None,
                        },
                        place,
                    );

                    Ty::Error
                },
            };
            let found = Ty::function(params.clone(), ret.clone());
            let member_type = class_shape
                .methods()
                .iter()
                .find(|method| method.member().name == member.name);

            let Some(method) = member_type else {
                self.report(
                    TypeError::LocalImplMemberNotInClass {
                        implementation: data.name.clone(),
                        member: member.name.clone(),
                    },
                    place,
                );

                continue;
            };

            let expected = method
                .ty()
                .substitute(class_shape.parameters(), head.args());
            let expected = self.normalize_given(expected);
            let expected = rename_member_params(&expected, method.member(), member_id);

            if !found.is_error() && found != expected {
                self.report(
                    TypeError::LocalImplMemberTypeMismatch {
                        implementation: data.name.clone(),
                        member: member.name.clone(),
                        expected: expected.clone(),
                        found,
                    },
                    place,
                );
            }

            let mut member_constraints = Vec::with_capacity(member.constraints.binders.len());

            for binder in &member.constraints.binders {
                let (application, mut errors) =
                    self.resolver
                        .class_application(&binder.ty, &parameter_kinds, &member_kinds);

                for error in errors.drain(..) {
                    self.report(error, place);
                }

                if let Some(application) = application {
                    member_constraints.push(application);
                }
            }

            members.insert(
                member_id,
                mlkc_hir_ty::CheckedLocalMember::new(
                    self.normalize_given(
                        method
                            .ty()
                            .substitute(class_shape.parameters(), head.args()),
                    ),
                    member_constraints,
                ),
            );
            provided.push((member_id, member.name.clone()));
            bodies.push((member_id, member.name.clone(), member.clone(), params, ret));
        }

        // A method the class requires is the methods its `required` formula names, and a method
        // a local impl does not provide may still be one the class defaults.
        for method in class_shape.methods() {
            if provided
                .iter()
                .any(|(_, name)| name == &method.member().name)
            {
                continue;
            }

            if class_shape.is_required(method.member()) {
                self.report(
                    TypeError::LocalImplMissingMember {
                        implementation: data.name.clone(),
                        member: method.member().name.clone(),
                    },
                    place,
                );
            }
        }

        // The context is discharged in the scopes the block is inside, and the impl becomes a
        // layer of the block before its own members are checked: a member may call a sibling
        // through the dictionary ([ADR-0036], [ADR-0037]).
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let assumptions = self.assumptions();
        let mut context = Vec::with_capacity(constraints.len());

        for goal in &constraints {
            let result = crate::goal::Solver::new(self.deps, self.owner.module(), &assumptions)
                .with_locals(&self.local_impls)
                .solve(goal);

            match result {
                crate::goal::GoalResult::Solved(evidence) => {
                    if let Some(source) = Self::goal_source(&evidence) {
                        self.record_rigid_goal(goal.clone(), source, &evidence);
                    }

                    context.push(evidence);
                },
                crate::goal::GoalResult::Deferred => {
                    self.report(
                        TypeError::DictionaryEntryCycle { goal: goal.clone() },
                        place,
                    );

                    context.push(Evidence::Error);
                },
                crate::goal::GoalResult::Unsatisfied { explicit, dropped } => {
                    self.report(
                        TypeError::UnsatisfiedConstraint {
                            goal: goal.clone(),
                            explicit: explicit.into_iter().map(|entity| entity.item).collect(),
                            dropped: dropped_candidates(dropped),
                        },
                        place,
                    );

                    context.push(Evidence::Error);
                },
                crate::goal::GoalResult::Ambiguous {
                    implementations,
                    locals,
                    binders,
                } => {
                    self.report(
                        TypeError::AmbiguousConstraint {
                            goal: goal.clone(),
                            implementations: implementations
                                .into_iter()
                                .map(|entity| entity.item)
                                .collect(),
                            locals,
                            binders,
                        },
                        place,
                    );

                    context.push(Evidence::Error);
                },
            }
        }

        let mut superclasses = Vec::with_capacity(class_shape.superclasses().len());

        for superclass in class_shape.superclasses() {
            let args: Vec<Ty> = superclass
                .args()
                .iter()
                .map(|arg| arg.substitute(class_shape.parameters(), head.args()))
                .collect();
            let goal = ClassApplication::new(superclass.class().clone(), args);
            let result = crate::goal::Solver::new(self.deps, self.owner.module(), &constraints)
                .with_locals(&self.local_impls)
                .solve(&goal);

            superclasses.push(match result {
                crate::goal::GoalResult::Solved(evidence) => {
                    if let Some(source) = Self::goal_source(&evidence) {
                        self.record_rigid_goal(goal.clone(), source, &evidence);
                    }

                    evidence
                },
                _ => Evidence::Error,
            });
        }

        self.local_impls
            .push(self.local_impl_self.clone().unwrap_or_else(|| {
                crate::goal::LocalImplApplication {
                    implementation: id,
                    name: data.name.clone(),
                    head: head.clone(),
                    parameters: parameters.clone(),
                    constraints: constraints.clone(),
                    equations: equations.clone(),
                }
            }));

        let assumptions_mark = self.local_assumptions.len();
        let names_mark = self.binder_names.len();

        self.local_assumptions.extend(constraints.iter().cloned());
        self.binder_names.extend(
            data.constraints
                .binders
                .iter()
                .map(|binder| binder.name.clone()),
        );

        for (member_id, _, member, params, ret) in bodies {
            for (pat, ty) in member.params.iter().zip(params) {
                self.bind_irrefutable(*pat, &Scheme {
                    ty: InferTy::of(&ty),
                    params: Vec::new(),
                });
            }

            if let Some(root) = self.body.local_member_root(member_id) {
                self.check(root, &InferTy::of(&ret));
            }
        }

        self.local_assumptions.truncate(assumptions_mark);
        self.binder_names.truncate(names_mark);

        self.local_impl_self = saved_self;

        Some(mlkc_hir_ty::CheckedLocalImpl::new(
            head,
            parameters,
            context,
            superclasses,
            equations,
            members,
        ))
    }

    /// Reads the signature of one function declared inside a body: the types of its parameters,
    /// and the type of its result.
    ///
    /// A signature is written where the function is declared, so a type it does not write is
    /// a mistake and not something to infer: what a call of the function takes and gives back is
    /// read before the body of the function is, the way the signature of a declaration of
    /// a module is ([ADR-0017]).
    ///
    /// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
    fn local_function(&mut self, place: ExprId, id: LocalFunctionId) -> DeclaredLocal {
        let data = self.body[id].clone();
        let mut params = Vec::with_capacity(data.params.len());

        for (index, pat) in data.params.iter().enumerate() {
            let annotation = data
                .signature
                .params
                .get(index)
                .and_then(|param| param.ty.as_ref());

            match annotation {
                Some(ty) if !matches!(ty, TypeRef::Infer) => {
                    let (resolved, errors) = self.resolver.type_of(ty);

                    for error in errors {
                        self.report_at(error, TypePlace::Pat(*pat));
                    }

                    params.push((*pat, InferTy::of(&self.normalize_given(resolved))));
                },
                _ => {
                    self.report_at(
                        TypeError::LocalFunctionMissingType {
                            function: data.name.clone(),
                            parameter: Some(index),
                        },
                        TypePlace::Pat(*pat),
                    );

                    params.push((*pat, InferTy::Error));
                },
            }
        }

        let ret = match data.signature.ret.as_ref() {
            Some(ty) if !matches!(ty, TypeRef::Infer) => {
                let (resolved, errors) = self.resolver.type_of(ty);

                for error in errors {
                    self.report(error, place);
                }

                InferTy::of(&self.normalize_given(resolved))
            },
            _ => {
                self.report(
                    TypeError::LocalFunctionMissingType {
                        function: data.name.clone(),
                        parameter: None,
                    },
                    place,
                );

                InferTy::Error
            },
        };

        DeclaredLocal { id, params, ret }
    }

    /// The type a parameter of a lambda takes: the type it writes, or a variable the body and
    /// the callers of the lambda work out.
    ///
    /// A type is read where a type belongs, and the lowering resolved the roots of a path of
    /// a body against the module: a name that is no type of the module is a name of another
    /// namespace, which the check is what reports --- the lowering reports a name that is not
    /// there at all.
    fn parameter_type(&mut self, param: &LambdaParam) -> InferTy {
        let place = TypePlace::Pat(param.pat);

        match &param.ty {
            // `?` written for a parameter of a lambda is a type to infer, as a parameter that
            // writes no type is: the body is where it is inferred from.
            Some(TypeRef::Infer) | None => self.engine.fresh_var(),
            Some(ty) => {
                if let TypeRef::Path(path) = ty
                    && matches!(path.anchor, PathAnchor::Unresolved)
                    && let Some(name) = path.root.name()
                    && self
                        .tree
                        .scope()
                        .get(name)
                        .is_some_and(|entry| entry.value.is_some() && entry.ty.is_none())
                {
                    self.report_at(TypeError::NotAType { name: name.clone() }, place);
                    return InferTy::Error;
                }

                let (resolved, errors) = self.resolver.type_of_body(ty);

                for error in errors {
                    self.report_at(error, place.clone());
                }

                InferTy::of(&self.normalize_given(resolved))
            },
        }
    }

    /// Binds a pattern to a type: what the pattern binds is what the type is.
    fn bind_pat(&mut self, pat: PatId, scheme: &Scheme) {
        match self.body[pat].clone() {
            Pat::Missing => self.record_pat(pat, InferTy::Error),
            Pat::Wildcard => self.record_pat(pat, scheme.ty.clone()),
            Pat::Bind(_) => {
                self.record_pat(pat, scheme.ty.clone());
                self.bindings.insert(pat, scheme.clone());
            },
            // A literal is refutable, and what it compares against is the value it is matched
            // with: the arms of a match are where one is read. A string literal compares the
            // bytes of the two strings, which the primitive of the string equality does
            // ([ADR-0018]).
            //
            // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
            Pat::Literal(literal) => {
                if let Literal::Int(value) = &literal
                    && !(INT_MIN..=INT_MAX).contains(value)
                {
                    self.report_at(
                        TypeError::IntOutOfRange { value: *value },
                        TypePlace::Pat(pat),
                    );
                }

                let literal_ty = self.literal_type(&literal);

                if let Err(error) = self.engine.unify(&scheme.ty, &literal_ty) {
                    match error {
                        UnifyError::Mismatch { expected, found } => {
                            let expected = self.engine.zonk(&expected);
                            let found = self.engine.zonk(&found);
                            self.report_at(
                                TypeError::TypeMismatch { expected, found },
                                TypePlace::Pat(pat),
                            );
                        },
                        UnifyError::Recursive => {
                            self.report_at(TypeError::RecursiveType, TypePlace::Pat(pat));
                        },
                    }
                }

                self.record_pat(pat, scheme.ty.clone());
            },
            // A path is a nullary constructor or a nullary type pattern, and a constructor
            // pattern destructures a value of a data type ([ADR-0035]).
            //
            // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
            Pat::Path(path) => self.bind_constructor_pat(pat, path, &[], scheme),
            Pat::Constructor { path, args } => {
                self.bind_constructor_pat(pat, path, &args, scheme);
            },
        }
    }

    /// Binds a pattern to a type, and reports one that does not match every value.
    ///
    /// A `let` and a parameter take irrefutable patterns only: a literal and a constructor of
    /// a type with more than one value are what the arms of a `match` are for ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn bind_irrefutable(&mut self, pat: PatId, scheme: &Scheme) {
        self.bind_pat(pat, scheme);

        if !self.irrefutable(pat) {
            self.report_at(TypeError::RefutablePattern, TypePlace::Pat(pat));
        }
    }

    /// Whether a pattern matches every value of the type it was bound to.
    fn irrefutable(&self, pat: PatId) -> bool {
        match &self.body[pat] {
            Pat::Missing | Pat::Wildcard | Pat::Bind(_) => true,
            Pat::Literal(_) => false,
            Pat::Path(_) => {
                self.pattern_constructor(pat)
                    .is_some_and(|(data, constructor)| {
                        self.data(&data).is_some_and(|shape| {
                            shape.is_single_constructor_closed()
                                && shape.full_field_count(constructor) == 0
                        })
                    })
            },
            Pat::Constructor { args, .. } => {
                let Some((data, constructor)) = self.pattern_constructor(pat) else {
                    return true;
                };
                let Some(shape) = self.data(&data) else {
                    return true;
                };

                shape.is_single_constructor_closed()
                    && shape.full_field_count(constructor) == args.len()
                    && args.iter().all(|arg| self.irrefutable(arg.pat()))
            },
        }
    }

    /// What a pattern path rooted at a data type a `local` block declares denotes.
    ///
    /// A local data type has no type pattern: the block is its whole visibility, so a private
    /// constructor would say nothing. The name of a constructor, written bare or after the
    /// type, is what a pattern names ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn local_pattern_member(
        &mut self,
        path: &PathData,
        id: LocalAdtId,
    ) -> (Option<PatternMember>, Vec<TypeError>) {
        let Some(shape) = self.resolver.local_data(id) else {
            return (None, Vec::new());
        };

        let selected = match path.segments.as_slice() {
            [] => path.root.name().cloned(),
            [segment] if segment.args.is_empty() => Some(segment.name.clone()),
            _ => None,
        };

        let Some(name) = selected else {
            return (None, vec![TypeError::NotAValue { name: path.name() }]);
        };

        if shape.constructor_named(&name).is_some() {
            (
                Some(PatternMember::Constructor(ConstructorLoc::new(
                    AdtRef::Local(id),
                    name,
                ))),
                Vec::new(),
            )
        } else {
            (None, vec![TypeError::NotAValue { name }])
        }
    }

    /// Binds a constructor pattern, or a type pattern, to the type it is matched against.
    ///
    /// The constructor is a function of its full fields, and the pattern supplies one
    /// subpattern per full field, positionally or by label ([ADR-0035]). The data's parameters
    /// are instantiated afresh, and the type the constructor gives back is unified with the
    /// type of the value.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn bind_constructor_pat(&mut self, pat: PatId, path: PathId, args: &[PatArg], scheme: &Scheme) {
        let path = self.body[path].clone();
        let (member, errors) = match path.anchor {
            PathAnchor::Local(LocalDefId::Data(id)) => self.local_pattern_member(&path, id),
            _ => self.resolver.pattern_member(&path),
        };

        for error in errors {
            self.report_at(error, TypePlace::Pat(pat));
        }

        let Some(member) = member else {
            self.bind_constructor_children(args, &[]);
            self.record_pat(pat, InferTy::Error);

            return;
        };

        self.pattern_members.insert(pat, member.clone());

        let (data, constructor) = match &member {
            PatternMember::Constructor(loc) => {
                let Some(shape) = self.data(&loc.data) else {
                    self.bind_constructor_children(args, &[]);
                    self.record_pat(pat, InferTy::Error);

                    return;
                };
                let Some(constructor) = shape.constructor_named(&loc.name) else {
                    self.bind_constructor_children(args, &[]);
                    self.record_pat(pat, InferTy::Error);

                    return;
                };

                (loc.data.clone(), constructor)
            },
            PatternMember::TypePattern(loc) => {
                let data = AdtRef::Module(loc.data.clone());
                let Some(shape) = self.data(&data) else {
                    self.bind_constructor_children(args, &[]);
                    self.record_pat(pat, InferTy::Error);

                    return;
                };
                let Some(constructor) = shape.type_pattern_constructor() else {
                    self.bind_constructor_children(args, &[]);
                    self.record_pat(pat, InferTy::Error);

                    return;
                };

                (data, constructor)
            },
        };

        let Some(shape) = self.data(&data) else {
            self.bind_constructor_children(args, &[]);
            self.record_pat(pat, InferTy::Error);

            return;
        };

        let constructor_ty = InferTy::of(&shape.constructor_type(constructor));
        let constructor_ty = self
            .engine
            .instantiate_owned(&constructor_ty, &data.var_owner());
        let (params, ret) = match self.engine.repr(&constructor_ty) {
            InferTy::Fn { params, ret } => (params, *ret),
            _ => (Vec::new(), InferTy::Error),
        };

        if let Err(error) = self.engine.unify(&scheme.ty, &ret) {
            self.report_unify_at(error, TypePlace::Pat(pat));
        }

        let field_count = params.len();
        let mut fields: Vec<Option<PatId>> = vec![None; field_count];
        let named = args.iter().any(|arg| matches!(arg, PatArg::Named { .. }));
        let positional = args.iter().any(|arg| matches!(arg, PatArg::Positional(_)));

        if named && positional {
            self.report_at(TypeError::MixedArguments, TypePlace::Pat(pat));
            self.bind_constructor_children(args, &params);
            self.record_pat(pat, scheme.ty.clone());

            return;
        }

        if named {
            for arg in args {
                let PatArg::Named { name, pat: sub } = arg else {
                    continue;
                };

                match shape.field_index(constructor, name) {
                    Some(field) if fields[field].is_none() => fields[field] = Some(*sub),
                    Some(_) => {
                        self.report_at(
                            TypeError::DuplicateField { name: name.clone() },
                            TypePlace::Pat(*sub),
                        );
                    },
                    None => {
                        self.report_at(
                            TypeError::NoField {
                                ty: Ty::Adt {
                                    adt: data.clone(),
                                    args: shape.parameters().to_vec(),
                                },
                                field: name.clone(),
                            },
                            TypePlace::Pat(*sub),
                        );
                    },
                }
            }

            if let Some(field) = fields.iter().position(Option::is_none) {
                let name = shape
                    .field_at(constructor, field)
                    .and_then(|field| field.label.clone())
                    .unwrap_or_else(Name::missing);

                self.report_at(TypeError::MissingField { name }, TypePlace::Pat(pat));
            }
        } else {
            if args.len() != field_count {
                self.report_at(
                    TypeError::ArgumentCount {
                        expected: field_count,
                        found: args.len(),
                    },
                    TypePlace::Pat(pat),
                );
            }

            for (field, arg) in args.iter().enumerate().take(field_count) {
                fields[field] = Some(arg.pat());
            }
        }

        for (field, sub) in fields.iter().enumerate() {
            let Some(sub) = sub else {
                continue;
            };

            let ty = params.get(field).cloned().unwrap_or(InferTy::Error);

            self.bind_pat(*sub, &Scheme {
                ty,
                params: Vec::new(),
            });
        }

        self.record_pat(pat, scheme.ty.clone());
    }

    /// Binds every subpattern of a constructor pattern to the error type: the constructor the
    /// pattern names could not be read, and what it binds still has to be known to the body.
    fn bind_constructor_children(&mut self, args: &[PatArg], params: &[InferTy]) {
        for (index, arg) in args.iter().enumerate() {
            let ty = params.get(index).cloned().unwrap_or(InferTy::Error);

            self.bind_pat(arg.pat(), &Scheme {
                ty,
                params: Vec::new(),
            });
        }
    }

    /// The type of a data type the language declares.
    fn builtin(&self, which: Builtin) -> InferTy {
        let adt = match which {
            Builtin::Int => self.deps.builtins().int(),
            Builtin::String => self.deps.builtins().string(),
            Builtin::Boolean => self.deps.builtins().boolean(),
            Builtin::Unit => self.deps.builtins().unit(),
        };

        InferTy::Adt {
            adt: AdtRef::Module(adt.clone()),
            args: Vec::new(),
        }
    }

    /// Records what an expression turned out to be.
    fn record_expr(&mut self, expr: ExprId, ty: InferTy) {
        self.expr_types.insert(expr, ty);
    }

    /// Records what a pattern turned out to be.
    fn record_pat(&mut self, pat: PatId, ty: InferTy) {
        self.pat_types.insert(pat, ty);
    }

    /// Reports an error at an expression.
    fn report(&mut self, error: TypeError, expr: ExprId) {
        self.report_at(error, TypePlace::Expr(expr));
    }

    /// Reports an error at a place.
    fn report_at(&mut self, error: TypeError, place: TypePlace) {
        self.diagnostics.push(TypeDiag::new(error, place));
    }

    /// Reports what unification failed at, with the types as a reader reads them.
    fn report_unify(&mut self, error: UnifyError, expr: ExprId) {
        self.report_unify_at(error, TypePlace::Expr(expr));
    }

    /// Reports what unification failed at, at the place that wrote what failed.
    fn report_unify_at(&mut self, error: UnifyError, place: TypePlace) {
        match error {
            UnifyError::Mismatch { expected, found } => {
                let expected = self.engine.zonk(&expected);
                let found = self.engine.zonk(&found);

                self.report_at(TypeError::TypeMismatch { expected, found }, place);
            },
            UnifyError::Recursive => self.report_at(TypeError::RecursiveType, place),
        }
    }

    /// The values to store: every recorded type resolved, a variable that was never resolved
    /// becoming the error type.
    fn finish(self) -> (CheckedBody, Vec<TypeDiag>) {
        let mut checked = CheckedBody::new();

        let mut goals = Vec::with_capacity(self.goal_records.len());

        for record in &self.goal_records {
            let goal = match &record.goal {
                PendingGoal::Flexible(goal) => self.displayed_goal(goal),
                PendingGoal::Rigid(goal) => goal.clone(),
            };
            let normal = ClassApplication::new(
                goal.class().clone(),
                goal.args()
                    .iter()
                    .map(|arg| self.normalize_given(arg.clone()))
                    .collect(),
            );

            goals.push(GoalRecord::new(
                goal,
                normal,
                record.source,
                record.evidence.clone(),
            ));
        }

        checked.set_goals(goals);

        for (expr, ty) in self.expr_types {
            checked.set_expr_type(expr, self.engine.zonk(&ty));
        }

        for (pat, ty) in self.pat_types {
            checked.set_pat_type(pat, self.engine.zonk(&ty));
        }

        for (local, ty) in self.local_types {
            checked.set_local_type(local, self.engine.zonk(&ty));
        }

        for (expr, member) in self.value_members {
            checked.set_value_member(expr, member);
        }

        for (pat, member) in self.pattern_members {
            checked.set_pattern_member(pat, member);
        }

        for (expr, evidence) in self.evidence {
            checked.set_evidence(expr, evidence);
        }

        for (expr, method) in self.dictionary_methods {
            let args = method
                .args
                .into_iter()
                .map(|arg| self.engine.zonk(&arg))
                .collect();

            checked.set_dictionary_method(
                expr,
                DictionaryMethod::new(
                    ClassApplication::new(method.class, args),
                    method.member,
                    method.superclass,
                    method.dictionary,
                ),
            );
        }

        for (id, local) in self.local_impls_checked {
            checked.set_local_impl(id, local);
        }

        let mut datas: Vec<_> = self.resolver.local_datas().iter().collect();
        datas.sort_by_key(|(id, _)| id.index());

        for (id, shape) in datas {
            checked.set_local_data(*id, shape.clone());
        }

        (checked, self.diagnostics)
    }
}

/// An equation a local impl writes, before its type is normalized: the associated type, the
/// equation's own parameters and kinds, and the type as resolved ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
type PendingEquation = (EntityLoc<AssocLoc>, Vec<Ty>, Vec<mlkc_hir_def::Kind>, Ty);

/// The choices of `choose` positions out of `count`, in ascending order.
///
/// The split of a flexible application is a choice of the data type's positions the
/// application captures, and the choices are its finite set ([ADR-0037] §7.3).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
fn combinations(count: usize, choose: usize) -> Vec<Vec<usize>> {
    if choose > count {
        return Vec::new();
    }

    let mut result = Vec::new();
    let mut current: Vec<usize> = (0..choose).collect();

    loop {
        result.push(current.clone());

        if choose == 0 {
            return result;
        }

        let mut index = choose;

        loop {
            if index == 0 {
                return result;
            }

            index -= 1;

            if current[index] != index + count - choose {
                break;
            }
        }

        current[index] += 1;

        for next in index + 1..choose {
            current[next] = current[next - 1] + 1;
        }
    }
}

/// The type arguments a path writes where a callee is read: the arguments of its last name
/// ([ADR-0034] §3.6).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
fn written_arguments(path: &PathData) -> &[TypeRef] {
    match path.segments.last() {
        Some(segment) => &segment.args,
        None => &path.root_args,
    }
}

/// The first data type `ty` names that one of `locals` declares, at any depth.
///
/// The types of a closure's parameters and result are walked: a closure whose type names a local
/// data type is one the block may not let out ([ADR-0035]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
fn first_local(ty: &Ty, locals: &[LocalAdtId]) -> Option<LocalAdtId> {
    match ty {
        Ty::Adt { adt, args } => {
            if let AdtRef::Local(id) = adt
                && locals.contains(id)
            {
                return Some(*id);
            }

            args.iter().find_map(|arg| first_local(arg, locals))
        },
        Ty::Project { args, .. } | Ty::Dict { args, .. } => {
            args.iter().find_map(|arg| first_local(arg, locals))
        },
        Ty::App { fun, args } => {
            first_local(fun, locals)
                .or_else(|| args.iter().find_map(|arg| first_local(arg, locals)))
        },
        Ty::Fn { params, ret } => {
            params
                .iter()
                .find_map(|param| first_local(param, locals))
                .or_else(|| first_local(ret, locals))
        },
        Ty::Lam { body, .. } => first_local(body, locals),
        Ty::Param(_) | Ty::Error | Ty::Arrow | Ty::Bound(_) => None,
    }
}

/// The methods the enclosing class or impl declares, by their names.
///
/// A body of a member names its siblings directly: the class's parameters are the body's, and
/// the method type is the member's. An impl sees its own methods first, and the class's default
/// methods, with the head's arguments substituted, after them ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// The impls a search dropped by their context, as a diagnostic names them ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
fn dropped_candidates(
    dropped: Vec<crate::goal::DroppedCandidate>,
) -> Vec<(ImplLoc, ClassApplication)> {
    dropped
        .into_iter()
        .map(|candidate| (candidate.implementation.item, candidate.goal))
        .collect()
}

/// A type with the parameters of a class or impl member read as a local member's ([ADR-0038]).
///
/// A class declares a method's own parameters; a method of a local impl owns its own, and the
/// two types say the same thing when the variables line up.
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
fn rename_member_params(ty: &Ty, from: &mlkc_hir_def::MemberLoc, to: LocalMemberId) -> Ty {
    match ty {
        Ty::Param(var) if matches!(&var.owner, TypeVarOwner::Member(owner) if owner == from) => {
            Ty::Param(TypeVarId {
                owner: TypeVarOwner::LocalMember(to),
                index: var.index,
            })
        },
        Ty::Adt { adt, args } => {
            Ty::Adt {
                adt: adt.clone(),
                args: args
                    .iter()
                    .map(|arg| rename_member_params(arg, from, to))
                    .collect(),
            }
        },
        Ty::Project { class, assoc, args } => {
            Ty::Project {
                class: class.clone(),
                assoc: assoc.clone(),
                args: args
                    .iter()
                    .map(|arg| rename_member_params(arg, from, to))
                    .collect(),
            }
        },
        Ty::Dict { class, args } => {
            Ty::Dict {
                class: class.clone(),
                args: args
                    .iter()
                    .map(|arg| rename_member_params(arg, from, to))
                    .collect(),
            }
        },
        Ty::App { fun, args } => {
            Ty::App {
                fun: Box::new(rename_member_params(fun, from, to)),
                args: args
                    .iter()
                    .map(|arg| rename_member_params(arg, from, to))
                    .collect(),
            }
        },
        Ty::Fn { params, ret } => {
            Ty::Fn {
                params: params
                    .iter()
                    .map(|param| rename_member_params(param, from, to))
                    .collect(),
                ret: Box::new(rename_member_params(ret, from, to)),
            }
        },
        Ty::Lam { binder, kind, body } => {
            Ty::Lam {
                binder: *binder,
                kind: kind.clone(),
                body: Box::new(rename_member_params(body, from, to)),
            }
        },
        other => other.clone(),
    }
}

fn class_members(
    deps: &CheckDeps,
    owner: &BodyEntityLoc,
    givens: &[ConstraintEquation],
) -> FxHashMap<Name, (mlkc_hir_def::MemberLoc, Ty)> {
    let mut members = FxHashMap::default();
    let BodyLoc::Member(member) = &owner.item else {
        return members;
    };
    let Some(types) = deps.types(owner.module()) else {
        return members;
    };

    match &member.owner {
        mlkc_hir_def::MemberOwner::Class(class) => {
            if let Some(shape) = types.class(class) {
                for method in shape.methods() {
                    members.insert(
                        method.member().name.clone(),
                        (
                            method.member().clone(),
                            normalize_type(deps, givens, method.ty().clone()),
                        ),
                    );
                }

                insert_superclass_members(
                    deps,
                    givens,
                    types,
                    &mut members,
                    shape,
                    shape.parameters(),
                );
            }
        },
        mlkc_hir_def::MemberOwner::Impl(implementation) => {
            for (loc, ty) in types.members() {
                if matches!(&loc.owner, mlkc_hir_def::MemberOwner::Impl(entity) if entity == implementation)
                {
                    members.insert(
                        loc.name.clone(),
                        (loc.clone(), normalize_type(deps, givens, ty.clone())),
                    );
                }
            }

            if let Some(shape) = types.implementation(implementation)
                && let Some(head) = shape.head()
                && let Some(class) = types.class(head.class())
            {
                for method in class.methods() {
                    members
                        .entry(method.member().name.clone())
                        .or_insert_with(|| {
                            (
                                method.member().clone(),
                                normalize_type(
                                    deps,
                                    givens,
                                    method.ty().substitute(class.parameters(), head.args()),
                                ),
                            )
                        });
                }

                insert_superclass_members(deps, givens, types, &mut members, class, head.args());
            }
        },
    }

    members
}

/// The normal form of a type the check holds, through the canonical value it was given.
///
/// A body written before the canonical value exists is checked without one, and its types stay
/// as they are ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
fn normalize_type(deps: &CheckDeps, givens: &[ConstraintEquation], ty: Ty) -> Ty {
    match deps.canonical() {
        Some(canonical) => canonical.normalize_with(&ty, givens),
        None => ty,
    }
}

/// Adds the methods of the direct superclasses of `class` to the members a body names.
///
/// A superclass method resolves under the subclass's constraint, through the superclass
/// dictionary the subclass dictionary carries ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn insert_superclass_members(
    deps: &CheckDeps,
    givens: &[ConstraintEquation],
    types: &mlkc_hir_ty::ModuleTypes,
    members: &mut FxHashMap<Name, (mlkc_hir_def::MemberLoc, Ty)>,
    class: &mlkc_hir_ty::ClassType,
    args: &[Ty],
) {
    for superclass in class.superclasses() {
        let super_args: Vec<Ty> = superclass
            .args()
            .iter()
            .map(|arg| arg.substitute(class.parameters(), args))
            .collect();
        let Some(super_shape) = types.class(superclass.class()) else {
            continue;
        };

        for method in super_shape.methods() {
            members
                .entry(method.member().name.clone())
                .or_insert_with(|| {
                    (
                        method.member().clone(),
                        normalize_type(
                            deps,
                            givens,
                            method
                                .ty()
                                .substitute(super_shape.parameters(), &super_args),
                        ),
                    )
                });
        }
    }
}

/// The names of the constraint binders the declaration of `owner` writes, in order.
///
/// A binder names a dictionary, and its name is what a qualified call reads a member through
/// ([ADR-0037]). The applications are in the surface; the names are lexical, and the item tree
/// of the module keeps them.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
fn binder_names(tree: &ItemTree, owner: &BodyEntityLoc) -> Vec<Name> {
    match &owner.item {
        BodyLoc::Function(loc) => {
            match tree.entity_data(ItemLoc::Function(loc.clone())) {
                Some(mlkc_hir_def::EntityData::Function(data)) => {
                    binder_names_of(&data.constraints)
                },
                _ => Vec::new(),
            }
        },
        BodyLoc::Const(_) => Vec::new(),
        BodyLoc::Member(member) => {
            let mut names = Vec::new();

            if let mlkc_hir_def::MemberOwner::Impl(implementation) = &member.owner
                && let Some(mlkc_hir_def::EntityData::Impl(data)) =
                    tree.entity_data(ItemLoc::Impl(implementation.item.clone()))
            {
                names.extend(binder_names_of(&data.constraints));
            }

            if let Some(constraints) = member_constraints(tree, member) {
                names.extend(binder_names_of(constraints));
            }

            names
        },
    }
}

/// The names of the binders of one constraint list, in order.
fn binder_names_of(constraints: &mlkc_hir_def::item_data::ConstraintListData) -> Vec<Name> {
    constraints
        .binders
        .iter()
        .map(|binder| binder.name.clone())
        .collect()
}

/// The constraints the member `member` declares, if the item tree holds them.
fn member_constraints<'a>(
    tree: &'a ItemTree,
    member: &mlkc_hir_def::MemberLoc,
) -> Option<&'a mlkc_hir_def::item_data::ConstraintListData> {
    match &member.owner {
        mlkc_hir_def::MemberOwner::Class(class) => {
            let Some(mlkc_hir_def::EntityData::Class(data)) =
                tree.entity_data(ItemLoc::Class(class.item.clone()))
            else {
                return None;
            };

            data.members
                .iter()
                .find(|candidate| {
                    candidate.name == member.name && candidate.disambiguator == member.disambiguator
                })
                .and_then(|candidate| {
                    match &candidate.data {
                        mlkc_hir_def::item_data::ClassMember::Function(function) => {
                            Some(&function.constraints)
                        },
                        mlkc_hir_def::item_data::ClassMember::Assoc(_) => None,
                    }
                })
        },
        mlkc_hir_def::MemberOwner::Impl(implementation) => {
            let Some(mlkc_hir_def::EntityData::Impl(data)) =
                tree.entity_data(ItemLoc::Impl(implementation.item.clone()))
            else {
                return None;
            };
            let mlkc_hir_def::item_data::ImplBodyData::Members(members) = &data.body else {
                return None;
            };

            members
                .iter()
                .find(|candidate| {
                    candidate.name == member.name && candidate.disambiguator == member.disambiguator
                })
                .and_then(|candidate| {
                    match &candidate.data {
                        mlkc_hir_def::item_data::ImplMember::Function(function) => {
                            Some(&function.constraints)
                        },
                        mlkc_hir_def::item_data::ImplMember::Assoc(_) => None,
                    }
                })
        },
    }
}

/// One function declared inside a body, as the check of a `local` read it: the patterns of its
/// parameters with the types they take, and the type of its result.
struct DeclaredLocal {
    /// The function in the arena of the body.
    id: LocalFunctionId,
    /// The pattern of every parameter, with the type it takes.
    params: Vec<(PatId, InferTy)>,
    /// The type of the result.
    ret: InferTy,
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use mlkc_hir_def::{
        AdtLoc, Body, BodyEntityLoc, BodyLoc, EntityLoc, ItemKind, ItemLoc, ItemLocLike, ItemTree,
        LocalDefId, ModuleId, ModuleScope, Name, Prelude, ProjectGraph, ProjectId, Resolution,
        Target, TypeVarId, UseLoc,
    };
    use mlkc_hir_ty::{Builtins, CheckDeps, Evidence, GoalSource, Ty};
    use mlkc_lower::{lower_body, lower_module};
    use mlkc_parser::parse;
    use mlkc_resolve::closure;
    use mlkc_syntax::ModuleRoot;
    use mlkc_vfs::{FileId, RelPathBuf};

    use super::{Expr, TypeError, check_body};
    use crate::signatures::resolve_module_types;

    /// The data types of the language, as a module of a test declares them.
    const BUILTINS: &str = "#[builtin]\ndata Int\n\n#[builtin]\ndata Unit\n\n#[builtin]\ndata String\n\n#[builtin]\ndata Bool\n";

    fn module(id: ModuleId, source: &str) -> (ItemTree, Vec<(BodyEntityLoc, Body)>) {
        let parsed = parse(source);
        let root = parsed.tree::<ModuleRoot>();
        let relative = RelPathBuf::try_from("main.mlk").expect("a relative path");
        let lowered = lower_module(
            id,
            &root,
            &Prelude::none(),
            &[ProjectId::new("std")],
            relative.as_path(),
        );
        let bodies = lowered
            .bodies
            .iter()
            .filter_map(|decl| {
                lower_body(&lowered.item_tree, &decl.decl, &[])
                    .map(|lowered_body| (decl.owner.clone(), lowered_body.body))
            })
            .collect();

        (lowered.item_tree, bodies)
    }

    fn entity(tree: &ItemTree, name: &str) -> EntityLoc {
        tree.entities()
            .find(|(item, _)| item.name() == Some(&Name::new(name)))
            .map(|(item, _)| {
                EntityLoc {
                    module: tree.module(),
                    item,
                }
            })
            .expect("the entity to be declared")
    }

    fn adt(tree: &ItemTree, name: &str) -> EntityLoc<AdtLoc> {
        let entity = entity(tree, name);

        EntityLoc {
            module: entity.module,
            item: AdtLoc::try_from(entity.item).expect("a data type"),
        }
    }

    /// The data types of the language, read off a module that declares all four.
    fn builtins(tree: &ItemTree) -> Builtins {
        Builtins::new(
            adt(tree, "Int"),
            adt(tree, "Unit"),
            adt(tree, "String"),
            adt(tree, "Bool"),
        )
    }

    fn ids() -> (ModuleId, ModuleId, ModuleId) {
        (
            ModuleId(FileId::from_raw(0)),
            ModuleId(FileId::from_raw(1)),
            ModuleId(FileId::from_raw(2)),
        )
    }

    /// The import of the module under `name`, as the resolution records it.
    fn import(tree: &ItemTree, name: &str) -> UseLoc {
        tree.entities()
            .find_map(|(item, _)| {
                match item {
                    ItemLoc::Use(use_loc) if item.name() == Some(&Name::new(name)) => Some(use_loc),
                    _ => None,
                }
            })
            .expect("the import to be declared")
    }

    /// The resolution of a module of a test: the names of the module are the ones the test
    /// hands over, and the imports resolved to the entities it hands over.
    fn resolution(tree: &ItemTree, imports: &[(&str, EntityLoc)]) -> Resolution {
        let mut targets = BTreeMap::new();

        for (name, entity) in imports {
            let target = match entity.item.kind() {
                ItemKind::Adt => Target::entity(Some(entity.clone()), None),
                _ => Target::entity(None, Some(entity.clone())),
            };

            targets.insert(import(tree, name), target);
        }

        Resolution::new(Arc::new(ModuleScope::default()), targets)
    }

    /// The deps of a module of a test: an empty world, and the closure of the module's own
    /// surface.
    fn deps(module: ModuleId, tree: &ItemTree, builtins: Builtins) -> CheckDeps {
        let graph = Arc::new(ProjectGraph::default());
        let closure = closure::of(module, tree, &graph, &BTreeMap::new(), &mut |_| None);

        CheckDeps::new(builtins)
            .with_graph(graph)
            .with_closure(closure)
    }

    #[test]
    fn a_method_body_is_checked_against_the_type_of_its_member() {
        let (std, a, _) = ids();
        let (std_tree, _) = module(std, BUILTINS);
        let std_builtins = builtins(&std_tree);
        let std_resolution = resolution(&std_tree, &[]);
        let std_deps = deps(std, &std_tree, std_builtins.clone());
        let (std_types, diagnostics) = resolve_module_types(&std_tree, &std_resolution, &std_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let std_types = Arc::new(std_types);

        let (a_tree, a_bodies) = module(
            a,
            "pub class Eq[a] =\n    fun eq(x: a, y: a): Bool = true\nend\n",
        );
        let a_resolution = resolution(&a_tree, &[]);
        let a_deps = deps(a, &a_tree, std_builtins).with_types(std, std_types);
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = a_deps.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| matches!(owner.item, BodyLoc::Member(_)))
            .expect("the method to own a body");
        assert!(
            owner.item.name() == Some(&Name::new("eq")),
            "the body is the method's",
        );

        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&std_tree, "Bool"))),
        );
    }

    #[test]
    fn a_default_method_calls_another_member_of_its_class() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\n    \
             fun neq(x: a, y: a): Bool = eq(x, y)\nend\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("neq")))
            .expect("the body of `neq`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&a_tree, "Bool"))),
        );
    }

    #[test]
    fn a_call_instantiates_the_type_parameters_its_list_writes() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub fun id[a](x: a): a = x\n\n\
             pub fun main(): Int = id[Int](1)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&a_tree, "Int"))),
        );
    }

    #[test]
    fn a_hole_in_a_call_instantiation_is_inferred() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub fun triple[a, b, c](x: a, y: b, z: c): a = x\n\n\
             pub fun main(): Int = triple[?, Int, Bool](1, 2, true)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&a_tree, "Int"))),
        );
    }

    #[test]
    fn a_trailing_hole_in_an_instantiation_warns() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub fun pair[a, b](x: a, y: b): a = x\n\n\
             pub fun main(): Int = pair[Int, ?](1, true)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (_, diagnostics) = check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| matches!(diagnostic.error(), TypeError::RedundantInference)),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_call_writes_more_type_arguments_than_the_callee_has() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub fun id[a](x: a): a = x\n\n\
             pub fun main(): Int = id[Int, Bool](1)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (_, diagnostics) = check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(diagnostic.error(), TypeError::InstantiationArity {
                    expected: 1,
                    found: 2,
                })
            }),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_class_method_is_called_through_its_class_with_a_dictionary() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub impl show-int : Show[Int] =\n    \
             fun show(x: Int): String = \"int\"\nend\n\n\
             pub fun main(): String = Show::show{{show-int}}(1)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&a_tree, "String"))),
        );

        let recorded = body
            .exprs()
            .iter()
            .any(|(expr, _)| checked.dictionary_method(expr).is_some());

        assert!(recorded, "the call through the class is recorded");

        // The call wrote `show-int` into its `{}` list: the goal records the entry as its
        // source, and the goal's normal form is what the call fixed ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        assert_eq!(checked.goals().len(), 1, "one goal is discharged");
        let goal = &checked.goals()[0];

        assert_eq!(goal.source(), GoalSource::Entry);
        assert_eq!(goal.goal(), goal.normal());
        assert_eq!(goal.goal().args(), [Ty::adt(adt(&a_tree, "Int"))]);
        assert!(matches!(goal.evidence(), Evidence::Impl { .. }));
    }

    #[test]
    fn a_local_impl_discharges_a_goal_of_its_block() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red | Green | Blue\n\n\
             pub fun display[a]{{s : Show[a]}}(x: a): String = \"x\"\n\n\
             pub fun main(): String =\n    local impl show-local : Show[Color] =\n        \
             fun show(x: Color): String = \"local\"\n    end in\n    display(Color::Red)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // The goal is not written in a `{}` list: the layer of the block serves it, and the
        // dictionary is the one the impl was declared with ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        assert_eq!(checked.goals().len(), 1, "one goal is discharged");
        let goal = &checked.goals()[0];

        assert_eq!(goal.source(), GoalSource::Impl);
        assert!(matches!(goal.evidence(), Evidence::LocalImpl(_)));
    }

    #[test]
    fn a_class_method_call_searches_the_dictionary() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub impl show-int : Show[Int] =\n    \
             fun show(x: Int): String = \"int\"\nend\n\n\
             pub fun main(): String = Show::show(1)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // The class dictionary the call writes no entry for is the goal search discharges,
        // exactly as it does for any other slot the call leaves open ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        let goal = checked
            .goals()
            .first()
            .expect("the call to discharge a goal");

        assert_eq!(goal.goal().args(), [Ty::adt(adt(&a_tree, "Int"))]);
        assert_eq!(goal.source(), GoalSource::Impl);
        assert!(matches!(goal.evidence(), Evidence::Impl { .. }));
    }

    #[test]
    fn a_class_method_call_with_no_dictionary_reports_the_goal() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub fun main(): String = Show::show(1)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (_, diagnostics) = check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);

        // The search the call runs is the search every goal runs; a goal it finds no
        // candidate for is the class call's own report, at the place the call is written.
        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(
                    diagnostic.error(),
                    TypeError::ClassCallWithoutDictionary { .. }
                )
            }),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_call_discharges_the_constraints_of_its_callee() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub impl show-int : Show[Int] =\n    \
             fun show(x: Int): String = \"int\"\nend\n\n\
             pub fun display[a]{{s : Show[a]}}(x: a): String = \"x\"\n\n\
             pub fun main(): String = display(1)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        assert_eq!(checked.goals().len(), 1, "one goal is discharged");
        let goal = &checked.goals()[0];

        assert_eq!(goal.source(), GoalSource::Impl);
        assert_eq!(goal.goal().args(), [Ty::adt(adt(&a_tree, "Int"))]);
    }

    #[test]
    fn a_goal_is_recorded_with_the_binder_that_supplies_it() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub fun display[a]{{s : Show[a]}}(x: a): String = \"x\"\n\n\
             pub fun through[a]{{s : Show[a]}}(x: a): String = display(x)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("through")))
            .expect("the body of `through`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        assert_eq!(checked.goals().len(), 1, "one goal is discharged");
        let goal = &checked.goals()[0];

        assert_eq!(goal.source(), GoalSource::Binder);
        assert!(matches!(goal.evidence(), Evidence::Assumption(0)));
    }

    #[test]
    fn a_goal_is_recorded_with_the_projection_that_supplies_it() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\nend\n\n\
             pub class Less[a] : Eq[a] =\n    fun less(x: a, y: a): Bool\nend\n\n\
             pub fun same[a]{{eq-a : Eq[a]}}(x: a, y: a): Bool = eq-a::eq(x, y)\n\n\
             pub fun below[a]{{less-a : Less[a]}}(x: a, y: a): Bool = same{{less-a}}(x, y)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("below")))
            .expect("the body of `below`");
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        assert_eq!(checked.goals().len(), 1, "one goal is discharged");
        let goal = &checked.goals()[0];

        assert_eq!(goal.source(), GoalSource::Projection);
        assert!(matches!(goal.evidence(), Evidence::Project { .. }));
    }

    #[test]
    fn a_call_with_no_impl_for_its_goal_is_reported() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub impl show-int : Show[Int] =\n    \
             fun show(x: Int): String = \"int\"\nend\n\n\
             pub fun display[a]{{s : Show[a]}}(x: a): String = \"x\"\n\n\
             pub fun main(): String = display(true)\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (_, diagnostics) = check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(diagnostic.error(), TypeError::UnsatisfiedConstraint { .. })
            }),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_goal_the_body_leaves_open_is_reported_at_its_end() {
        let (_, a, _) = ids();
        let source = format!(
            "{BUILTINS}\n\
             pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub fun anything[a]{{s : Show[a]}}(): String = \"x\"\n\n\
             pub fun main(): String = anything()\n"
        );
        let (a_tree, a_bodies) = module(a, &source);
        let a_resolution = resolution(&a_tree, &[]);
        let base = deps(a, &a_tree, builtins(&a_tree));
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &base);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_deps = base.with_types(a, Arc::new(a_types));

        let (owner, body) = a_bodies
            .iter()
            .find(|(owner, _)| owner.item.name() == Some(&Name::new("main")))
            .expect("the body of `main`");
        let (_, diagnostics) = check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(diagnostic.error(), TypeError::DeferredConstraint { .. })
            }),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_body_reads_the_surface_of_its_own_module_and_of_the_modules_it_names() {
        let (std, a, b) = ids();

        // The library: the data types of the language, and nothing else.
        let (std_tree, _) = module(std, BUILTINS);
        let std_builtins = builtins(&std_tree);
        let std_resolution = resolution(&std_tree, &[]);
        let std_deps = deps(std, &std_tree, std_builtins.clone());
        let (std_types, diagnostics) = resolve_module_types(&std_tree, &std_resolution, &std_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let std_types = Arc::new(std_types);

        let int = adt(&std_tree, "Int");

        // Module `a`: a function whose written signature names the `Int` of the library.
        let (a_tree, a_bodies) = module(
            a,
            "use project::std::Int\npub fun double(value: Int): Int = value\n",
        );
        let a_resolution = resolution(&a_tree, &[("Int", EntityLoc::from(int.clone()))]);
        let a_deps = deps(a, &a_tree, std_builtins.clone()).with_types(std, std_types.clone());
        let (a_types, diagnostics) = resolve_module_types(&a_tree, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let a_types = Arc::new(a_types);
        let a_deps = a_deps.with_types(a, a_types.clone());

        let (owner, body) = &a_bodies[0];
        let (checked, diagnostics) =
            check_body(owner.clone(), &a_tree, body, &a_resolution, &a_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(checked.expr_type(body.root()), Some(&Ty::adt(int.clone())));
        assert_eq!(
            checked.pat_type(body.params()[0]),
            Some(&Ty::adt(int.clone())),
        );

        // Module `b`: a body that calls the function of `a`, whose type it reads from `a`'s
        // surface.
        let (b_tree, b_bodies) = module(
            b,
            "use project::std::Int\nuse project::a::double\nfun main(): Int = double(1)\n",
        );
        let b_resolution = resolution(&b_tree, &[
            ("Int", EntityLoc::from(int.clone())),
            ("double", entity(&a_tree, "double")),
        ]);
        let b_deps = deps(b, &b_tree, std_builtins)
            .with_types(std, std_types)
            .with_types(a, a_types);
        let (b_types, diagnostics) = resolve_module_types(&b_tree, &b_resolution, &b_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let b_deps = b_deps.with_types(b, Arc::new(b_types));

        let (owner, body) = &b_bodies[0];
        let (checked, diagnostics) =
            check_body(owner.clone(), &b_tree, body, &b_resolution, &b_deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(checked.expr_type(body.root()), Some(&Ty::adt(int)));
    }

    #[test]
    fn an_if_is_a_value_of_the_type_its_branches_agree_on() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun pick(low: Bool, high: Bool): Int = \
             if low then 1 elif high then 2 else 3\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let int = Ty::adt(adt(&tree, "Int"));
        let boolean = Ty::adt(adt(&tree, "Bool"));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(checked.expr_type(body.root()), Some(&int));

        // Every condition is a `Bool`, and every branch is an `Int`: the arms after the first
        // are checked against it, and a branch that is a `let` is as much a value as any other.
        let Expr::If {
            cond,
            then_,
            arms,
            otherwise,
        } = &body[body.root()]
        else {
            panic!("an `if` is the root of the body");
        };

        assert_eq!(checked.expr_type(*cond), Some(&boolean));
        assert_eq!(checked.expr_type(*then_), Some(&int));
        assert_eq!(
            checked.expr_type(otherwise.expect("the choice to have an `else`")),
            Some(&int),
        );

        for arm in arms {
            assert_eq!(checked.expr_type(arm.cond), Some(&boolean));
            assert_eq!(checked.expr_type(arm.body), Some(&int));
        }
    }

    #[test]
    fn a_condition_that_is_not_a_bool_is_reported() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun wrong(): Int = if 1 then 2 else 3\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::TypeMismatch { expected, found }
                    if *expected == Ty::adt(adt(&tree, "Bool"))
                        && *found == Ty::adt(adt(&tree, "Int"))
            ),
            "{diagnostics:?}",
        );

        // The branches agree on `Int`, and a condition that is not a `Bool` does not take the
        // value of the expression away: what the `if` is is still known.
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&tree, "Int"))),
        );
    }

    #[test]
    fn an_if_without_an_else_selects_the_unit_its_arms_are() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun log(flag: Bool): Unit =\n    if flag then\n        log(flag)\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let boolean = Ty::adt(adt(&tree, "Bool"));
        let unit = Ty::adt(adt(&tree, "Unit"));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // An `if` without an `else` selects no value: its arms are `Unit`, and so it is.
        assert_eq!(checked.expr_type(body.root()), Some(&unit));

        let Expr::If {
            cond,
            then_,
            otherwise,
            ..
        } = &body[body.root()]
        else {
            panic!("an `if` is the root of the body");
        };

        assert!(otherwise.is_none(), "the choice to have no `else`");
        assert_eq!(checked.expr_type(*cond), Some(&boolean));
        assert_eq!(checked.expr_type(*then_), Some(&unit));
    }

    #[test]
    fn an_arm_that_is_not_a_unit_is_reported_when_there_is_no_else() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun wrong(flag: Bool): Unit = if flag then 1\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // The arm is what the choice selects when the condition holds, and a choice that
        // selects no value selects a `Unit`.
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::TypeMismatch { expected, found }
                    if *expected == Ty::adt(adt(&tree, "Unit"))
                        && *found == Ty::adt(adt(&tree, "Int"))
            ),
            "{diagnostics:?}",
        );
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&tree, "Unit"))),
        );
    }

    #[test]
    fn branches_of_different_types_are_reported() {
        let (id, ..) = ids();
        let source =
            format!("{BUILTINS}\nfun wrong(flag: Bool): Int = if flag then 1 else \"text\"\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // The first branch is what the arms after it are checked against: the branch that is
        // not an `Int` is what is reported, and not the `if` around it.
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::TypeMismatch { expected, found }
                    if *expected == Ty::adt(adt(&tree, "Int"))
                        && *found == Ty::adt(adt(&tree, "String"))
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_lambda_is_a_function_of_its_parameters() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(value: Int): Int = (fn(x) => x + value)(1)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let int = Ty::adt(adt(&tree, "Int"));
        assert_eq!(checked.expr_type(body.root()), Some(&int));

        let Expr::Call { callee, args, .. } = &body[body.root()] else {
            panic!("the root to be a call");
        };
        assert_eq!(args.len(), 1, "the call to pass one argument");

        // What is called is the lambda, and the argument and the body fix what its parameter
        // is: the sum makes it an `Int` --- it reads the `value` of the enclosing body as
        // well --- and the call takes an `Int` and gives one back.
        assert_eq!(
            checked.expr_type(*callee),
            Some(&Ty::function(vec![int.clone()], int.clone())),
        );
        assert_eq!(checked.expr_type(args[0]), Some(&int));

        let Expr::Lambda { params, .. } = &body[*callee] else {
            panic!("the callee to be a lambda");
        };
        assert_eq!(checked.pat_type(params[0].pat), Some(&int));
    }

    #[test]
    fn a_function_declared_inside_a_body_is_checked_and_called() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun main(value: Int): Int = local fun double(x: Int): Int = x * 2 in \
             double(value)\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let int = Ty::adt(adt(&tree, "Int"));
        assert_eq!(checked.expr_type(body.root()), Some(&int));

        // The type of the function the `local` declares is recorded with the body, and it is
        // the signature the function writes: a function declared inside a body is not
        // generalized, the way a declaration of a module is not.
        let local = body
            .local_function_ids()
            .next()
            .expect("a function declared inside the body");
        assert_eq!(
            checked.local_type(LocalDefId::Function(local)),
            Some(&Ty::function(vec![int.clone()], int.clone())),
        );

        // The parameter of the function takes the type its signature writes.
        assert_eq!(checked.pat_type(body[local].params[0]), Some(&int));
    }

    #[test]
    fn a_function_declared_inside_a_body_may_call_itself_and_the_ones_written_after_it() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun main(value: Int): Bool = local\n    fun even(x: Int): Bool = if x == 0 \
             then true else odd(x - 1)\n    fun odd(x: Int): Bool = if x == 0 then false \
             else even(x - 1)\nin even(value)\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let boolean = Ty::adt(adt(&tree, "Bool"));
        assert_eq!(checked.expr_type(body.root()), Some(&boolean));

        // Both names are functions of the body, and each of them is checked against its own
        // signature.
        for local in body.local_function_ids() {
            assert_eq!(
                checked.local_type(LocalDefId::Function(local)),
                Some(&Ty::function(
                    vec![Ty::adt(adt(&tree, "Int"))],
                    boolean.clone()
                )),
            );
        }
    }

    #[test]
    fn a_call_of_a_function_declared_inside_a_body_checks_its_arguments() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun main(): Int = local fun double(x: Int): Int = x * 2 in double(true)\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // What a call passes is checked against the signature of the function it calls, the way
        // a call of a function of the module is.
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::TypeMismatch { expected, found }
                    if *expected == Ty::adt(adt(&tree, "Int"))
                        && *found == Ty::adt(adt(&tree, "Bool"))
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn the_result_of_a_function_declared_inside_a_body_is_its_signature() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = local fun wrong(): Int = true in 0\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // The body of the function is checked against the type its signature gives back, and
        // the expression after the `in` is checked on its own.
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::TypeMismatch { expected, found }
                    if *expected == Ty::adt(adt(&tree, "Int"))
                        && *found == Ty::adt(adt(&tree, "Bool"))
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_function_declared_inside_a_body_is_not_a_value() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = local fun one(): Int = 1 in one\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // The name of a function is what a call calls, and not a value the language has, the way
        // the name of a function of a module is ([ADR-0018]).
        //
        // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::NotAValue { name } if name == &Name::new("one")
        ));
    }

    #[test]
    fn a_function_declared_inside_a_body_writes_its_types() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = local fun id(x) = x in id(1)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // A signature is what a call of the function reads, and a type it does not write is
        // a mistake: the parameter and the result are both reported.
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::LocalFunctionMissingType {
                    function,
                    parameter: Some(0),
                } if function == &Name::new("id")
            ),
            "{diagnostics:?}",
        );
        assert!(
            matches!(
                diagnostics[1].error(),
                TypeError::LocalFunctionMissingType {
                    function,
                    parameter: None,
                } if function == &Name::new("id")
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_lambda_parameter_takes_the_type_it_writes() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = (fn(x: Int) => x)(1)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let int = Ty::adt(adt(&tree, "Int"));
        let Expr::Call { callee, .. } = &body[body.root()] else {
            panic!("the root to be a call");
        };

        assert_eq!(
            checked.expr_type(*callee),
            Some(&Ty::function(vec![int.clone()], int.clone())),
        );

        let Expr::Lambda { params, .. } = &body[*callee] else {
            panic!("the callee to be a lambda");
        };
        assert_eq!(checked.pat_type(params[0].pat), Some(&int));
    }

    #[test]
    fn a_lambda_parameter_left_to_infer_is_inferred_from_the_body() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = (fn(x: ?) => x + 1)(2)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let int = Ty::adt(adt(&tree, "Int"));
        let Expr::Call { callee, .. } = &body[body.root()] else {
            panic!("the root to be a call");
        };

        assert_eq!(
            checked.expr_type(*callee),
            Some(&Ty::function(vec![int.clone()], int.clone())),
        );
    }

    #[test]
    fn a_lambda_bound_by_a_let_is_used_at_two_types() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun main(): Int =\n    let id = fn(x) => x in\n    let _ = id(true) in\n    id(1)\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // The same lambda is read as a function of `Bool` and of `Int`: a lambda bound by
        // a `let` is generalized like any other value of it.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            checked.expr_type(body.root()),
            Some(&Ty::adt(adt(&tree, "Int"))),
        );
    }

    #[test]
    fn a_lambda_bound_by_a_let_reads_as_the_parameter_it_was_generalized_over() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = let id = fn(x) => x in id(1)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let Expr::Let { expr: init, .. } = &body[body.root()] else {
            panic!("a `let` is the root of the body");
        };
        let Expr::Lambda {
            params,
            body: lambda,
            ..
        } = &body[*init]
        else {
            panic!("the right side of the `let` to be a lambda");
        };

        // The lambda generalized over its parameter, and every place the variable of it was
        // recorded at reads as that parameter: one parameter on both sides of the arrow, and
        // nothing of it a mistake.
        let param = Ty::Param(TypeVarId {
            owner: owner.var_owner(),
            index: 0,
        });
        let function = Ty::function(vec![param.clone()], param.clone());

        assert_eq!(checked.expr_type(*init), Some(&function));
        assert_eq!(checked.pat_type(params[0].pat), Some(&param));
        assert_eq!(checked.expr_type(*lambda), Some(&param));
    }

    #[test]
    fn a_lambda_parameter_that_is_not_its_argument_is_reported() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun main(): Int = (fn(x: Int) => x)(true)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::TypeMismatch { expected, found }
                    if *expected == Ty::adt(adt(&tree, "Int"))
                        && *found == Ty::adt(adt(&tree, "Bool"))
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_lambda_parameter_type_that_names_a_value_is_reported() {
        let (id, ..) = ids();
        let source =
            format!("{BUILTINS}\nfun value(): Int = 1\nfun main(): Int = (fn(x: value) => x)(1)\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        // The module declares `value` before `main`, so the body of `main` is the last one.
        let (owner, body) = bodies.last().expect("the body of `main`");
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // A name written where a type belongs is a type of the module, and a value of it is
        // a mistake the check reports: the lowering reports a name that is not there at all.
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            matches!(
                diagnostics[0].error(),
                TypeError::NotAType { name } if *name == Name::new("value")
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn arithmetic_comparisons_and_lets_are_typed_by_the_rules_of_the_check() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\nfun main(): Int = let x = 1 in x + 2\nfun compare(): Bool = 1 == 2 && 3 < 4\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let int = Ty::adt(adt(&tree, "Int"));
        let boolean = Ty::adt(adt(&tree, "Bool"));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(checked.expr_type(body.root()), Some(&int));

        // The binding of the `let` is an `Int`, and so is what the body computes.
        let Expr::Let { pat, .. } = &body[body.root()] else {
            panic!("a `let` is the root of the body");
        };
        assert_eq!(checked.pat_type(*pat), Some(&int));

        let (owner, body) = &bodies[1];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(checked.expr_type(body.root()), Some(&boolean));
    }

    #[test]
    fn a_truth_value_is_a_bool() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun truth(): Bool = true\nfun untruth(): Bool = false\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let boolean = Ty::adt(adt(&tree, "Bool"));

        for (owner, body) in &bodies {
            let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            assert_eq!(checked.expr_type(body.root()), Some(&boolean));
        }
    }

    #[test]
    fn a_literal_out_of_the_range_of_int_is_reported() {
        let (id, ..) = ids();
        let source = format!("{BUILTINS}\nfun big(): Int = 1099511627776\n");
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let (owner, body) = &bodies[0];
        let (checked, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);

        // The range of a literal is the meaning of the type it is written with, so the check is
        // what reports it ([ADR-0018]).
        //
        // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::IntOutOfRange { value } if *value == 1_099_511_627_776
        ));

        // The literal is still an `Int`: what is wrong is the value, and not the type.
        let int = Ty::adt(adt(&tree, "Int"));
        assert_eq!(checked.expr_type(body.root()), Some(&int));
    }

    #[test]
    fn equality_is_over_int_bool_and_string_for_now() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\n\
             fun ints(left: Int, right: Int): Bool = left != right\n\
             fun booleans(left: Bool, right: Bool): Bool = left == right\n\
             fun strings(left: String, right: String): Bool = left == right\n\
             fun mixed(left: String, right: Int): Bool = left == right\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let check = |index: usize| {
            let (owner, body) = &bodies[index];
            check_body(owner.clone(), &tree, body, &resolution, &deps)
        };

        // Equality is over `Int`, `Bool`, and `String`: the primitive of MIR exists for the
        // three.
        assert!(check(0).1.is_empty(), "{:?}", check(0).1);
        assert!(check(1).1.is_empty(), "{:?}", check(1).1);
        assert!(check(2).1.is_empty(), "{:?}", check(2).1);

        // Two operands that do not check against each other are one mismatch, and not a mismatch
        // and a missing equality: a mistake is reported once.
        let (_, diagnostics) = check(3);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::TypeMismatch { .. }
        ));
    }

    #[test]
    fn a_function_is_not_a_value() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\n\
             fun id(x: Int): Int = x\n\
             fun bound(): Int = let f = id in f(1)\n\
             fun called(): Int = id(1)\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        // The name of a function in the position of a callee is what a call calls.
        let (owner, body) = &bodies[2];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // The same name bound like a value denotes no value: the language has no function
        // value yet, and MIR has nothing to lower one to ([ADR-0019]).
        //
        // [ADR-0019]: ../../docs/adr/0019-mir.md
        let (owner, body) = &bodies[1];
        let (_, diagnostics) = check_body(owner.clone(), &tree, body, &resolution, &deps);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::NotAValue { name } if name == &Name::new("id")
        ));
    }

    #[test]
    fn a_mistake_is_reported_once_and_absorbs_what_it_meets() {
        let (id, ..) = ids();
        let source = format!(
            "{BUILTINS}\n\
             fun wrong(): Bool = 1\n\
             fun arity(): Int = one(1, 2)\n\
             fun one(x: Int): Int = x\n\
             fun text(): String = \"s\"\n\
             fun adt_as_value(): Int = Int\n"
        );
        let (tree, bodies) = module(id, &source);
        let resolution = resolution(&tree, &[]);
        let deps = deps(id, &tree, builtins(&tree));
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let deps = deps.with_types(id, Arc::new(types));

        let int = Ty::adt(adt(&tree, "Int"));
        let boolean = Ty::adt(adt(&tree, "Bool"));
        let string = Ty::adt(adt(&tree, "String"));

        let check = |index: usize| {
            let (owner, body) = &bodies[index];
            check_body(owner.clone(), &tree, body, &resolution, &deps)
        };

        // `Bool` where `Int` belongs: one mismatch, and the expression is the error type.
        let (checked, diagnostics) = check(0);
        assert_eq!(diagnostics.len(), 1);
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::TypeMismatch { expected, found }
                if expected == &boolean && found == &int
        ));
        assert_eq!(checked.expr_type(bodies[0].1.root()), Some(&Ty::Error));

        // A call with the wrong number of arguments: one report, and the call is the result.
        let (checked, diagnostics) = check(1);
        assert_eq!(diagnostics.len(), 1);
        assert!(matches!(diagnostics[0].error(), TypeError::ArgumentCount {
            expected: 1,
            found: 2
        }));
        assert_eq!(checked.expr_type(bodies[1].1.root()), Some(&int));

        // A string literal is a `String`.
        let (checked, diagnostics) = check(3);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(checked.expr_type(bodies[3].1.root()), Some(&string));

        // A data type written where a value belongs.
        let (_, diagnostics) = check(4);
        assert_eq!(diagnostics.len(), 1);
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::NotAValue { .. }
        ));
    }
}
