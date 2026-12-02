//! The HIR of one body: the expressions, the patterns, the paths,
//! and the entities declared inside one function.
//!
//! A body has no name of its own.
//! It is the body of an entity, and the entity's name plus the syntax it was lowered from
//! identify it; everything inside it is addressed positionally,
//! which is sound because the body is one value that is never sliced.

use std::{fmt, ops::Index};

use mlkc_intern::Interned;
use mlkc_la_arena::{Arena, ArenaMap, Idx};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    def_map::{LocalScope, Namespace},
    id::{LocalAdtId, LocalConstId, LocalDefId, LocalFunctionId, LocalImplId, LocalMemberId},
    item_data::{
        ConstraintListData, ConstructorData, DeriveData, DictionaryEntryData, FieldData, Signature,
        TypeParameterData,
    },
    name::Name,
    path::{PathAnchor, PathData, PathId},
    type_ref::{TypeRef, TypeVarId, TypeVarOwner},
};

/// The id of an expression inside one body.
pub type ExprId = Idx<Expr>;

/// The id of a pattern inside one body.
pub type PatId = Idx<Pat>;

/// An expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// An expression that is missing: the syntax was broken.
    Missing,
    /// A path, resolved as far as the module alone can resolve it.
    Path(PathId),
    /// A literal.
    Literal(Literal),
    /// A call: the callee, the dictionaries it supplies, and the arguments in the order they
    /// are written ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    Call {
        /// The expression that is called.
        callee: ExprId,
        /// The arguments, in the order they are written.
        args: Vec<ExprId>,
        /// The dictionaries the call supplies, in the order they are written.
        ///
        /// An entry fills the binder of the callee it names, and its own braces are the list
        /// the goals of its context are discharged in ([ADR-0037]).
        ///
        /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        dictionaries: Vec<DictionaryEntryData>,
    },
    /// A field read: the value the field is on, and the name of the field.
    Field {
        /// The value the field is read from.
        receiver: ExprId,
        /// The name of the field, as it is written.
        field: Name,
    },
    /// A binary operation.
    Binary {
        /// The left operand.
        lhs: ExprId,
        /// The operator.
        op: BinaryOp,
        /// The right operand.
        rhs: ExprId,
    },
    /// A prefix operation: a sign written in front of an expression.
    ///
    /// The sign is kept as a node of its own rather than folded into what it applies to:
    /// what it means is a question about the type of the operand, which the HIR does not
    /// answer.
    Unary {
        /// The operator.
        op: UnaryOp,
        /// The operand.
        operand: ExprId,
    },
    /// A `let`: a pattern, the expression it is bound to, and the body it is visible in.
    ///
    /// A spelling that binds a value is lowered to one: the value of a pipeline is bound by
    /// a `let` under a name no module can write ([ADR-0014]).
    ///
    /// [ADR-0014]: ../../docs/adr/0014-syntactic-sugar.md
    Let {
        /// The pattern the binding introduces.
        pat: PatId,
        /// The expression bound to the pattern.
        expr: ExprId,
        /// The expression the binding is visible in.
        body: ExprId,
    },
    /// A function written where a value belongs: `fn(a, b) => expr`.
    ///
    /// What the lambda is is its parameters, its body, and the bindings of the enclosing body
    /// its body reads: a lambda is a value that carries the environment it cannot make itself,
    /// which is what [`BodyBuilder::captures`] works out.
    Lambda {
        /// The parameters, in the order they are declared.
        params: Vec<LambdaParam>,
        /// The expression that is the body.
        body: ExprId,
        /// The bindings of the enclosing body the body reads, in the order they are first
        /// written, each once.
        captures: Vec<PatId>,
    },
    /// A `local`: the items it declares, and the expression they are visible in.
    ///
    /// The items are the items of a module written where a value belongs: each of them is an
    /// entity of the enclosing body ([`LocalDefId`]), and what the entity is made of --- its
    /// signature, the patterns of its parameters, its root expression --- is read from the body
    /// itself. The expression after the `in` is what the names of the items are visible in, and
    /// the items see one another and themselves, which is what a recursive function is written
    /// with.
    ///
    /// A function declared inside a body is given its own parameters only: what the body that
    /// declares it binds is not part of it, and a path of it that names one is a mistake the
    /// lowering reports. What the body of one reads of the module it reaches without an
    /// environment, the way a function of the module does.
    Local {
        /// The entities the items declare, in the order they are written.
        items: Vec<LocalDefId>,
        /// The expression the names of the items are visible in.
        body: ExprId,
    },
    /// A choice between expressions: a condition, the expression it selects, the `elif` arms
    /// written after it, and the expression selected when no condition holds.
    If {
        /// The condition, which is a `Bool`.
        cond: ExprId,
        /// The expression selected when the condition holds.
        then_: ExprId,
        /// The `elif` arms, in the order they are written.
        arms: Vec<IfArm>,
        /// The expression selected when no condition holds.
        ///
        /// An `if` without one selects no value: its arms are `Unit`, and so it is.
        otherwise: Option<ExprId>,
    },
    /// A choice between the arms a value is matched against: the value, and the arms in the
    /// order they are written.
    ///
    /// The arms are tried in order, and the value is evaluated once. What the patterns of the
    /// arms bind is visible in the body of an arm and nowhere else.
    Match {
        /// The value the patterns are matched against.
        scrutinee: ExprId,
        /// The arms, in the order they are written.
        arms: Vec<MatchArm>,
    },
}

/// One `elif` arm of an [`Expr::If`]: its own condition and the expression it selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IfArm {
    /// The condition, which is a `Bool`.
    pub cond: ExprId,
    /// The expression selected when the condition holds.
    pub body: ExprId,
}

/// One arm of an [`Expr::Match`]: the pattern, and the expression it selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchArm {
    /// The pattern the scrutinee is matched against.
    pub pat: PatId,
    /// The expression selected when the pattern matches.
    pub body: ExprId,
}

/// One parameter of an [`Expr::Lambda`]: the pattern it binds, and the type it takes.
///
/// A lambda has no signature to write a type in, and a parameter may take one next to the
/// pattern it binds. The type is what the module wrote, resolved the way a type of a body is:
/// its names are looked for in the type namespace of the module ([`BodyBuilder::finish`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LambdaParam {
    /// The pattern the parameter binds.
    pub pat: PatId,
    /// The type the parameter takes, where the module wrote one.
    pub ty: Option<TypeRef>,
}

/// A binary operator, as the language spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinaryOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `&&`
    And,
    /// `||`
    Or,
}

impl BinaryOp {
    /// The operator as it is written.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::And => "&&",
            Self::Or => "||",
        }
    }
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A unary operator, as the language spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnaryOp {
    /// `-`
    Neg,
    /// `+`
    Pos,
}

impl UnaryOp {
    /// The operator as it is written.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Neg => "-",
            Self::Pos => "+",
        }
    }
}

impl fmt::Display for UnaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pat {
    /// A pattern that is missing: the syntax was broken.
    Missing,
    /// `_`.
    Wildcard,
    /// A name the pattern binds.
    Bind(Name),
    /// A literal the value is compared with: `0`, `"text"`, `true`.
    Literal(Literal),
    /// A path: a nullary constructor or a nullary type pattern.
    ///
    /// What the path denotes is decided by what it names: a constructor of a data type, or the
    /// type pattern of a data type whose single constructor is private. A path of one lowercase
    /// name is a binding, and it is a [`Pat::Bind`] rather than a pattern of this shape.
    Path(PathId),
    /// A constructor pattern, or a type pattern written as a call.
    Constructor {
        /// The path naming the constructor or the type.
        path: PathId,
        /// The arguments, positional or named, in the order they are written.
        args: Vec<PatArg>,
    },
}

/// One argument of a [`Pat::Constructor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatArg {
    /// A pattern of a field the constructor declares by position.
    Positional(PatId),
    /// A pattern of a field the constructor declares by this name.
    Named {
        /// The label the argument names.
        name: Name,
        /// The pattern matched against the field.
        pat: PatId,
    },
}

impl PatArg {
    /// The pattern of the argument.
    pub fn pat(&self) -> PatId {
        match self {
            Self::Positional(pat) | Self::Named { pat, .. } => *pat,
        }
    }
}

/// A literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Literal {
    /// An integer literal, with the value the source wrote.
    Int(i64),
    /// A truth value, with the value the word it is written with means.
    Bool(bool),
    /// A string literal, with the value its escapes decode to.
    Str(Interned<str>),
}

/// What a function declared inside a body is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFunctionData {
    /// The name the function is declared under.
    pub name: Name,
    /// The signature a caller reads.
    pub signature: Signature,
    /// The patterns of the parameters, in the order they are declared.
    ///
    /// The types of the parameters are the ones [`Self::signature`] holds, position by position:
    /// a signature is what a caller reads, and the patterns are what the body of the function is
    /// checked and lowered with.
    pub params: Vec<PatId>,
}

/// What a constant declared inside a body is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalConstData {
    /// The name the constant is declared under.
    pub name: Name,
    /// The type of the constant, as written.
    pub ty: Option<TypeRef>,
}

/// What a data type declared inside a body is ([ADR-0035], [ADR-0038]).
///
/// A local data type is declared in a `local` block: it has the shape of a module data type,
/// and the block is its whole visibility. It has no attributes, no visibility, and no type
/// pattern --- a private constructor is redundant where nothing outside the block can match ---
/// and its field types may name its own parameters and module types only ([ADR-0035]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAdtData {
    /// The name the data type is declared under.
    pub name: Name,
    /// The parameters the data type is applied to, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The header fields, in the order they are written.
    pub fields: Vec<FieldData>,
    /// The constructors, in the order they are written.
    pub constructors: Vec<ConstructorData>,
    /// The impls the declaration derives ([ADR-0039]).
    ///
    /// A derived impl of a local data type is a local impl of the same block.
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    pub derives: Vec<DeriveData>,
}

/// What an impl declared inside a body is ([ADR-0036], [ADR-0038]).
///
/// A local impl is a declaration of a `local` block: its parameters and context are the ones
/// it writes, its head is a class application over module types, and its members are the
/// functions of the block that type its dictionary.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalImplData {
    /// The name the impl is declared under.
    pub name: Name,
    /// The type parameters of the impl, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The class application of the head, as written.
    pub head: TypeRef,
    /// The context the impl binds, as written.
    pub constraints: ConstraintListData,
    /// The associated types the impl provides, in the order it declares them.
    pub associates: Vec<LocalImplAssocData>,
    /// The methods the impl provides, in the order it declares them.
    pub members: Vec<LocalImplMemberData>,
}

/// An associated type an impl declared inside a body provides ([ADR-0036], [ADR-0038]).
///
/// The equation is the type the projection reduces to; a class may declare an associated type
/// with parameters of its own, and the equation binds them.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalImplAssocData {
    /// The place of the member among the impl's members, in declaration order.
    ///
    /// It is the index of the type variables the associated type's own parameters are owned
    /// by, and it shares its space with the methods of the impl.
    pub index: u32,
    /// The name the associated type is declared under.
    pub name: Name,
    /// The associated type's own parameters, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The type the projection reduces to, as written; `None` when the impl writes none.
    pub ty: Option<TypeRef>,
}

/// A method an impl declared inside a body provides ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalImplMemberData {
    /// The place of the member among the impl's members, in declaration order.
    ///
    /// It is the index of the member's id, and it shares its space with the associated types
    /// of the impl.
    pub index: u32,
    /// The name the member is declared under.
    pub name: Name,
    /// The type parameters of the member, in the order they are declared.
    pub parameters: Vec<TypeParameterData>,
    /// The signature a caller reads.
    pub signature: Signature,
    /// The constraints the member binds, as written.
    pub constraints: ConstraintListData,
    /// The patterns of the parameters, in the order they are declared.
    pub params: Vec<PatId>,
}

/// The HIR of one body.
#[derive(Debug, PartialEq, Eq)]
pub struct Body {
    root: ExprId,
    exprs: Arena<Expr>,
    pats: Arena<Pat>,
    paths: Arena<PathData>,
    local_functions: Arena<LocalFunctionData>,
    local_consts: Arena<LocalConstData>,
    local_adts: Arena<LocalAdtData>,
    local_impls: Arena<LocalImplData>,
    local_function_roots: ArenaMap<LocalFunctionId, ExprId>,
    local_const_roots: ArenaMap<LocalConstId, ExprId>,
    local_member_roots: FxHashMap<LocalMemberId, ExprId>,
    params: Vec<PatId>,
}

impl Body {
    /// The root expression of the owner of this body.
    pub fn root(&self) -> ExprId {
        self.root
    }

    /// The patterns of the parameters of the owner, in the order they are declared.
    pub fn params(&self) -> &[PatId] {
        &self.params
    }

    /// The expressions of the body, the ones of its local entities included.
    pub fn exprs(&self) -> &Arena<Expr> {
        &self.exprs
    }

    /// The patterns of the body, the ones of its local entities included.
    pub fn pats(&self) -> &Arena<Pat> {
        &self.pats
    }

    /// The paths of the body, in the order they were first written.
    pub fn paths(&self) -> &Arena<PathData> {
        &self.paths
    }

    /// The functions declared inside the body.
    pub fn local_functions(&self) -> &Arena<LocalFunctionData> {
        &self.local_functions
    }

    /// The ids of the functions declared inside the body, in the order they are declared.
    pub fn local_function_ids(&self) -> impl Iterator<Item = LocalFunctionId> + '_ {
        self.local_functions
            .iter()
            .map(|(id, _)| LocalFunctionId(id))
    }

    /// The constants declared inside the body.
    pub fn local_consts(&self) -> &Arena<LocalConstData> {
        &self.local_consts
    }

    /// The root expression of a function declared inside the body.
    pub fn local_function_root(&self, id: LocalFunctionId) -> Option<ExprId> {
        self.local_function_roots.get(id).copied()
    }

    /// The root expression of a constant declared inside the body.
    pub fn local_const_root(&self, id: LocalConstId) -> Option<ExprId> {
        self.local_const_roots.get(id).copied()
    }

    /// The data types declared inside the body.
    pub fn local_adts(&self) -> &Arena<LocalAdtData> {
        &self.local_adts
    }

    /// The ids of the data types declared inside the body, in the order they are declared.
    pub fn local_adt_ids(&self) -> impl Iterator<Item = LocalAdtId> + '_ {
        self.local_adts.iter().map(|(id, _)| LocalAdtId(id))
    }

    /// The impls declared inside the body.
    pub fn local_impls(&self) -> &Arena<LocalImplData> {
        &self.local_impls
    }

    /// The ids of the impls declared inside the body, in the order they are declared.
    pub fn local_impl_ids(&self) -> impl Iterator<Item = LocalImplId> + '_ {
        self.local_impls.iter().map(|(id, _)| LocalImplId(id))
    }

    /// The root expression of a method of an impl declared inside the body.
    pub fn local_member_root(&self, id: LocalMemberId) -> Option<ExprId> {
        self.local_member_roots.get(&id).copied()
    }
}

impl Index<ExprId> for Body {
    type Output = Expr;

    fn index(&self, id: ExprId) -> &Self::Output {
        &self.exprs[id]
    }
}

impl Index<PatId> for Body {
    type Output = Pat;

    fn index(&self, id: PatId) -> &Self::Output {
        &self.pats[id]
    }
}

impl Index<PathId> for Body {
    type Output = PathData;

    fn index(&self, id: PathId) -> &Self::Output {
        &self.paths[id]
    }
}

impl Index<LocalFunctionId> for Body {
    type Output = LocalFunctionData;

    fn index(&self, id: LocalFunctionId) -> &Self::Output {
        &self.local_functions[id.0]
    }
}

impl Index<LocalConstId> for Body {
    type Output = LocalConstData;

    fn index(&self, id: LocalConstId) -> &Self::Output {
        &self.local_consts[id.0]
    }
}

impl Index<LocalImplId> for Body {
    type Output = LocalImplData;

    fn index(&self, id: LocalImplId) -> &Self::Output {
        &self.local_impls[id.0]
    }
}

impl Index<LocalAdtId> for Body {
    type Output = LocalAdtData;

    fn index(&self, id: LocalAdtId) -> &Self::Output {
        &self.local_adts[id.0]
    }
}

/// Builds the body of one entity.
///
/// The builder owns the arenas, so that a caller allocates nodes and declares local entities
/// in the order the lowering meets them, and a root that is only known later
/// is set when it is known.
#[derive(Debug, Default)]
pub struct BodyBuilder {
    root: Option<ExprId>,
    exprs: Arena<Expr>,
    pats: Arena<Pat>,
    paths: Arena<PathData>,
    /// The paths the body holds, by value, so that a path written twice is one entry.
    path_ids: FxHashMap<PathData, PathId>,
    /// The paths the compiler wrote rather than a body: a generated path is anchored against
    /// the value namespace of the module, which a written body leaves to the check.
    generated_paths: FxHashSet<PathId>,
    local_functions: Arena<LocalFunctionData>,
    local_consts: Arena<LocalConstData>,
    local_adts: Arena<LocalAdtData>,
    local_impls: Arena<LocalImplData>,
    local_function_roots: ArenaMap<LocalFunctionId, ExprId>,
    local_const_roots: ArenaMap<LocalConstId, ExprId>,
    local_member_roots: FxHashMap<LocalMemberId, ExprId>,
    params: Vec<PatId>,
}

impl BodyBuilder {
    /// A builder with no nodes in it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates an expression.
    pub fn alloc_expr(&mut self, expr: Expr) -> ExprId {
        self.exprs.alloc(expr)
    }

    /// Allocates a pattern.
    pub fn alloc_pat(&mut self, pat: Pat) -> PatId {
        self.pats.alloc(pat)
    }

    /// Interns a path: the body holds one entry per path, however many places the path is
    /// written in.
    ///
    /// A path is a value rather than a place: two paths written the same way that denote the
    /// same thing are one path, and what tells the places apart is the expression that holds
    /// each of them. A place no module wrote --- the binding of a pipeline is one --- is
    /// interned by the same rule.
    pub fn intern_path(&mut self, path: PathData) -> PathId {
        if let Some(id) = self.path_ids.get(&path) {
            return *id;
        }

        let id = self.paths.alloc(path.clone());
        self.path_ids.insert(path, id);

        id
    }

    /// Interns a path the compiler writes, such as one a deriving clause generated.
    ///
    /// A generated path that is a bare name names a value of the module --- `string-append`
    /// in a derived `Show` is one --- and the module's value namespace is what gives it its
    /// meaning. A written body leaves a bare name to the check, where it may name a member of
    /// the class or impl the body is of, so only a generated path is anchored here.
    pub fn intern_generated_path(&mut self, path: PathData) -> PathId {
        let id = self.intern_path(path);
        self.generated_paths.insert(id);

        id
    }

    /// Declares a function inside the body, and returns its id.
    pub fn declare_local_function(&mut self, data: LocalFunctionData) -> LocalFunctionId {
        LocalFunctionId(self.local_functions.alloc(data))
    }

    /// Sets the root expression of a function declared inside the body.
    pub fn set_local_function_root(&mut self, id: LocalFunctionId, root: ExprId) {
        self.local_function_roots.insert(id, root);
    }

    /// Declares a constant inside the body, and returns its id.
    pub fn declare_local_const(&mut self, data: LocalConstData) -> LocalConstId {
        LocalConstId(self.local_consts.alloc(data))
    }

    /// Sets the root expression of a constant declared inside the body.
    pub fn set_local_const_root(&mut self, id: LocalConstId, root: ExprId) {
        self.local_const_roots.insert(id, root);
    }

    /// The data types declared inside the body so far.
    pub fn local_adts(&self) -> &Arena<LocalAdtData> {
        &self.local_adts
    }

    /// Declares a data type inside the body, and returns its id.
    pub fn declare_local_adt(&mut self, data: LocalAdtData) -> LocalAdtId {
        LocalAdtId(self.local_adts.alloc(data))
    }

    /// Declares an impl inside the body, and returns its id.
    pub fn declare_local_impl(&mut self, data: LocalImplData) -> LocalImplId {
        LocalImplId(self.local_impls.alloc(data))
    }

    /// Sets the root expression of a method of an impl declared inside the body.
    pub fn set_local_member_root(&mut self, id: LocalMemberId, root: ExprId) {
        self.local_member_roots.insert(id, root);
    }

    /// Adds a pattern of a parameter of the owner, in the order the parameters are declared.
    pub fn push_param(&mut self, pat: PatId) {
        self.params.push(pat);
    }

    /// Sets the root expression of the owner of this body.
    pub fn set_root(&mut self, root: ExprId) {
        self.root = Some(root);
    }

    /// The bindings of the enclosing body a lambda captures: the free variables of its body.
    ///
    /// A path of the body that names a binding is free when the binding is one the lambda does
    /// not make: neither a parameter of it nor a `let` inside it. What is captured is the
    /// binding, and not the name: a `let` inside the lambda that shadows a name of the
    /// enclosing body changes which binding the paths after it read, and the analysis reads the
    /// paths the body holds, not the names they were written with.
    ///
    /// A name of the module is not a variable of the body: a lambda reaches the declarations of
    /// the module wherever it runs, so what it captures is only what it cannot reach without
    /// an environment.
    ///
    /// A lambda written inside the body is a value of it, and what is free in it is not free in
    /// the lambda being analyzed: its captures are read as the names it needs of the body it is
    /// written in, and a binding the analyzed lambda makes does not reach the list.
    ///
    /// The list is in the order the body first writes each binding, and a binding written twice
    /// is one entry: what the list is read for is the environment to build, and building it
    /// once is what building it means.
    ///
    /// # Panics
    ///
    /// Panics if `body` or a node it reaches is not an expression of this builder: the
    /// analysis walks a body its lowering built, where every field holds a node of the body.
    pub fn captures(&self, body: ExprId, params: &[PatId]) -> Vec<PatId> {
        let mut bound: FxHashSet<PatId> = FxHashSet::default();
        let mut captures = Vec::new();

        for param in params {
            self.bind_pattern(*param, &mut bound);
        }

        self.free_variables(body, &mut bound, &mut captures);

        captures
    }

    /// Adds the patterns a pattern binds to the bindings in scope.
    ///
    /// A pattern binds the names at its leaves: a binding is one, and the arguments of a
    /// constructor pattern are where the bindings of a destructuring pattern are written.
    fn bind_pattern(&self, pat: PatId, bound: &mut FxHashSet<PatId>) {
        match &self.pats[pat] {
            Pat::Bind(_) => {
                bound.insert(pat);
            },
            Pat::Constructor { args, .. } => {
                for arg in args {
                    self.bind_pattern(arg.pat(), bound);
                }
            },
            // A wildcard, a literal, a path, and a pattern that is missing bind nothing.
            Pat::Missing | Pat::Wildcard | Pat::Literal(_) | Pat::Path(_) => {},
        }
    }

    /// Collects the bindings of `expr` that `bound` does not hold, and the bindings nested
    /// lambdas capture that it does not hold either.
    ///
    /// `bound` grows as the walk meets the bindings of the expression: a `let` binds what is
    /// after it, and not what it is bound to, which is the order the lowering resolved the
    /// paths of the body in.
    fn free_variables(
        &self,
        expr: ExprId,
        bound: &mut FxHashSet<PatId>,
        captures: &mut Vec<PatId>,
    ) {
        match &self.exprs[expr] {
            Expr::Missing | Expr::Literal(_) => {},
            Expr::Path(path) => {
                if let PathAnchor::Binding(pat) = self.paths[*path].anchor
                    && !bound.contains(&pat)
                    && !captures.contains(&pat)
                {
                    captures.push(pat);
                }
            },
            Expr::Call {
                callee,
                args,
                dictionaries,
            } => {
                self.free_variables(*callee, bound, captures);

                for arg in args {
                    self.free_variables(*arg, bound, captures);
                }

                // A dictionary entry names a binder of the declaration, which is a hidden
                // parameter of the body and not a value a lambda captures ([ADR-0037]).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                let _ = dictionaries;
            },
            Expr::Field { receiver, .. } => self.free_variables(*receiver, bound, captures),
            Expr::Binary { lhs, rhs, .. } => {
                self.free_variables(*lhs, bound, captures);
                self.free_variables(*rhs, bound, captures);
            },
            Expr::Unary { operand, .. } => self.free_variables(*operand, bound, captures),
            Expr::Let { pat, expr, body } => {
                self.free_variables(*expr, bound, captures);
                self.bind_pattern(*pat, bound);
                self.free_variables(*body, bound, captures);
            },
            Expr::If {
                cond,
                then_,
                arms,
                otherwise,
            } => {
                self.free_variables(*cond, bound, captures);
                self.free_variables(*then_, bound, captures);

                for arm in arms {
                    self.free_variables(arm.cond, bound, captures);
                    self.free_variables(arm.body, bound, captures);
                }

                if let Some(otherwise) = otherwise {
                    self.free_variables(*otherwise, bound, captures);
                }
            },
            // A lambda is a value the body holds: what its own body reads of this one is
            // what it captures, which is already the free variables of it, and walking the
            // body of it again would read the parameters of the inner lambda as free names
            // of the outer one.
            Expr::Lambda {
                captures: inner, ..
            } => {
                for pat in inner {
                    if !bound.contains(pat) && !captures.contains(pat) {
                        captures.push(*pat);
                    }
                }
            },
            // A `local` declares items inside the body, and a function declared inside a body is
            // given its own parameters only: it reads nothing of the body that declares it, so
            // nothing of it is free in the body that holds the `local`. The expression after the
            // `in` is read the way the body of a `let` is.
            Expr::Local { body, .. } => self.free_variables(*body, bound, captures),
            Expr::Match { scrutinee, arms } => {
                self.free_variables(*scrutinee, bound, captures);

                for arm in arms {
                    // What an arm binds is visible in the arm and nowhere else: the next arm
                    // is matched against the value with the bindings it had before.
                    let mut arm_bound = bound.clone();
                    self.bind_pattern(arm.pat, &mut arm_bound);
                    self.free_variables(arm.body, &mut arm_bound, captures);
                }
            },
        }
    }

    /// Finishes the body, resolving the anchors the types it writes left unresolved.
    ///
    /// Which names the paths of a body are rooted at is what the lowering of the body decides
    /// --- the bindings of the body are what only it knows --- and a name it left unresolved is
    /// a name a later stage reads. A type is not such a name: a type is read where a type
    /// belongs, so the names of it are looked for in the type namespace of the module, which is
    /// what `scope` is.
    ///
    /// # Panics
    ///
    /// Panics if the body has no root expression.
    /// A body is the body of an entity, and an entity that owns one has a root;
    /// a lowering that forgets to set it is a bug, not an input to recover from.
    pub fn finish(mut self, scope: &LocalScope) -> Body {
        // The names the body declares itself. A type written in the body may name a data type
        // a `local` block declares, and a name of the block is not a name of the module: the
        // resolution against the module leaves it unresolved, and it is anchored here, after the
        // types of the module are resolved, so that a declaration of the block shadows the
        // module ([ADR-0035]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        let locals: Vec<(Name, PathAnchor)> = self
            .local_adts
            .iter()
            .map(|(raw, data)| {
                (
                    data.name.clone(),
                    PathAnchor::Local(LocalDefId::Data(LocalAdtId(raw))),
                )
            })
            .collect();

        for (id, path) in self.paths.iter_mut() {
            for arg in &mut path.root_args {
                arg.resolve(scope);
            }

            for segment in &mut path.segments {
                for arg in &mut segment.args {
                    arg.resolve(scope);
                }
            }

            // A body built by hand --- one a `deriving` clause generated --- names a module
            // through a qualified path, and the scope is what says what the root denotes: a name
            // of the module or an import of it, which the lowering of a written body would have
            // anchored ([ADR-0039]).
            //
            // A path with no segment is left unresolved: inside the body of a class or impl
            // member a bare name may name a member, and only the check knows which one.
            //
            // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
            if matches!(path.anchor, PathAnchor::Unresolved)
                && path.segments.is_empty()
                && self.generated_paths.contains(&id)
                && let Some(name) = path.root.name()
            {
                let anchor = scope.anchor(name, Namespace::Value);

                if !matches!(anchor, PathAnchor::Unresolved) {
                    path.anchor = anchor;
                }
            }

            if matches!(path.anchor, PathAnchor::Unresolved)
                && !path.segments.is_empty()
                && let Some(name) = path.root.name()
            {
                // A generated body of a data type of the body names its constructors through
                // the data type, and a local data type is a name of the body, not of the module
                // ([ADR-0035], [ADR-0039]).
                //
                // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
                // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
                let local = locals.iter().rev().find(|(declared, anchor)| {
                    declared == name && matches!(anchor, PathAnchor::Local(_))
                });

                if let Some((_, anchor)) = local {
                    path.anchor = anchor.clone();
                } else {
                    // A generated name with a segment is a constructor path or the name of a
                    // module. A data type the module declares wins over a prelude name it is
                    // given, which is the rule a written type path already follows; a class is
                    // not a type here, and a path through one is left to the check.
                    let anchor = if self.generated_paths.contains(&id) {
                        let anchor = scope.anchor(name, Namespace::Ty);

                        if matches!(anchor, PathAnchor::Unresolved) {
                            scope.anchor(name, Namespace::Module)
                        } else {
                            anchor
                        }
                    } else {
                        scope.anchor(name, Namespace::Module)
                    };

                    if !matches!(anchor, PathAnchor::Unresolved) {
                        path.anchor = anchor;
                    }
                }
            }
        }

        // A parameter of a lambda is where a type is written inside a body, and so are the type
        // arguments of a dictionary entry; a type is read where a type belongs, so the names of
        // it are looked for in the type namespace of the module, which is what `scope` is.
        for expr in self.exprs.values_mut() {
            match expr {
                Expr::Lambda { params, .. } => {
                    for param in params {
                        if let Some(ty) = &mut param.ty {
                            ty.resolve(scope);
                            ty.anchor_locals(&locals);
                        }
                    }
                },
                Expr::Call { dictionaries, .. } => {
                    for dictionary in dictionaries {
                        dictionary.resolve(scope, &[]);
                        dictionary.anchor_locals(&locals);
                    }
                },
                _ => {},
            }
        }

        // The signature of a function declared inside a body is written in that body as well:
        // a type is read where a type belongs, wherever it is written.
        for data in self.local_functions.values_mut() {
            data.signature.resolve(scope);
            data.signature.anchor_locals(&locals);
        }

        // A data type declared inside a body names its own parameters the way a module data
        // type does, and the owner of the variables is the local entity ([ADR-0035],
        // [ADR-0038]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
        for (raw, data) in self.local_adts.iter_mut() {
            let data_id = LocalAdtId(raw);
            let vars = parameters(
                &data.parameters,
                TypeVarOwner::Local(LocalDefId::Data(data_id)),
            );

            for field in &mut data.fields {
                field.ty.resolve_with(scope, &vars);
                field.ty.anchor_locals(&locals);
            }

            for constructor in &mut data.constructors {
                for field in &mut constructor.fields {
                    field.ty.resolve_with(scope, &vars);
                    field.ty.anchor_locals(&locals);
                }
            }

            for derive in &mut data.derives {
                derive.class.resolve_with(scope, &vars);
                derive.class.anchor_locals(&locals);
                derive.constraints.resolve(scope, &vars);
                derive.constraints.anchor_locals(&locals);
            }
        }

        // An impl declared inside a body names its own parameters, and a method of it names
        // the parameters of the impl and its own: both are type variables of the body, and a
        // path rooted at one is anchored to it before the check reads the type ([ADR-0038]).
        //
        // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
        for (raw, data) in self.local_impls.iter_mut() {
            let implementation = LocalImplId(raw);
            let vars = parameters(
                &data.parameters,
                TypeVarOwner::Local(LocalDefId::Impl(implementation)),
            );

            data.head.resolve_with(scope, &vars);
            data.head.anchor_locals(&locals);
            data.constraints.resolve(scope, &vars);
            data.constraints.anchor_locals(&locals);

            for associate in &mut data.associates {
                let owner =
                    TypeVarOwner::LocalMember(LocalMemberId::new(implementation, associate.index));
                let mut associate_vars = vars.clone();

                associate_vars.extend(parameters(&associate.parameters, owner));

                if let Some(ty) = &mut associate.ty {
                    ty.resolve_with(scope, &associate_vars);
                    ty.anchor_locals(&locals);
                }
            }

            for member in &mut data.members {
                let owner =
                    TypeVarOwner::LocalMember(LocalMemberId::new(implementation, member.index));
                let mut member_vars = vars.clone();

                member_vars.extend(parameters(&member.parameters, owner));
                member.signature.resolve_with(scope, &member_vars);
                member.signature.anchor_locals(&locals);
                member.constraints.resolve(scope, &member_vars);
                member.constraints.anchor_locals(&locals);
            }
        }

        debug_assert_eq!(
            self.local_function_roots.iter().count(),
            self.local_functions.len(),
            "every function declared inside a body has a root",
        );
        debug_assert_eq!(
            self.local_const_roots.iter().count(),
            self.local_consts.len(),
            "every constant declared inside a body has a root",
        );

        Body {
            root: self.root.expect("a body has a root expression"),
            exprs: self.exprs,
            pats: self.pats,
            paths: self.paths,
            local_functions: self.local_functions,
            local_consts: self.local_consts,
            local_adts: self.local_adts,
            local_impls: self.local_impls,
            local_function_roots: self.local_function_roots,
            local_const_roots: self.local_const_roots,
            local_member_roots: self.local_member_roots,
            params: self.params,
        }
    }
}

/// The type variables a list of parameters declares, by their names.
fn parameters(parameters: &[TypeParameterData], owner: TypeVarOwner) -> Vec<(Name, TypeVarId)> {
    parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            (parameter.name.clone(), TypeVarId {
                owner: owner.clone(),
                index: index as u32,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use mlkc_vfs::FileId;

    use super::{
        BinaryOp, Body, BodyBuilder, Expr, ExprId, Interned, LambdaParam, Literal, LocalDefId,
        LocalFunctionData, LocalScope, Name, Pat, PatId, PathData, Signature,
    };
    use crate::{
        id::{EntityLoc, FunctionLoc, ItemLoc, ItemLocData, ModuleId},
        path::PathAnchor,
    };

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    fn entity(name: &str) -> EntityLoc {
        EntityLoc {
            module: module(),
            item: ItemLoc::Function(FunctionLoc(ItemLocData {
                name: Some(Name::new(name)),
                disambiguator: 0,
            })),
        }
    }

    /// A body of one function: `let x = 1 in g(x)`.
    fn body_with_a_call() -> Body {
        let mut builder = BodyBuilder::new();
        let name = builder.intern_path(PathData::ident(
            Name::new("g"),
            PathAnchor::Item(entity("g")),
        ));
        let callee = builder.alloc_expr(Expr::Path(name));
        let literal = builder.alloc_expr(Expr::Literal(Literal::Int(1)));
        let pat = builder.alloc_pat(Pat::Bind(Name::new("x")));
        let binding =
            builder.intern_path(PathData::ident(Name::new("x"), PathAnchor::Binding(pat)));
        let bound = builder.alloc_expr(Expr::Path(binding));
        let call = builder.alloc_expr(Expr::Call {
            callee,
            args: vec![bound],
            dictionaries: Vec::new(),
        });
        let root = builder.alloc_expr(Expr::Let {
            pat,
            expr: literal,
            body: call,
        });
        builder.set_root(root);

        builder.finish(&LocalScope::default())
    }

    #[test]
    fn a_body_of_the_same_shape_is_the_same_value() {
        // The driver keeps the value it has when a new one is equal to it;
        // a body that was lowered twice from the same text has to compare equal.
        assert_eq!(body_with_a_call(), body_with_a_call());
    }

    #[test]
    fn the_root_and_the_parameters_are_kept() {
        let mut builder = BodyBuilder::new();
        let missing = builder.alloc_expr(Expr::Missing);
        let pat = builder.alloc_pat(Pat::Wildcard);
        builder.push_param(pat);
        builder.set_root(missing);
        let body = builder.finish(&LocalScope::default());

        assert_eq!(body.root(), missing);
        assert_eq!(body.params(), [pat]);
        assert_eq!(body[missing], Expr::Missing);
        assert_eq!(body[pat], Pat::Wildcard);
    }

    #[test]
    fn a_local_function_keeps_its_root() {
        let mut builder = BodyBuilder::new();
        let local = builder.declare_local_function(LocalFunctionData {
            name: Name::new("helper"),
            signature: Signature::default(),
            params: Vec::new(),
        });
        let root = builder.alloc_expr(Expr::Literal(Literal::Str(Interned::new_str("hi"))));
        builder.set_local_function_root(local, root);
        builder.set_root(root);
        let body = builder.finish(&LocalScope::default());

        assert_eq!(body.local_function_root(local), Some(root));
        assert_eq!(body[local].name, Name::new("helper"));
        // The expressions of a local entity live in the arena of the enclosing body.
        assert_eq!(body.exprs().len(), 1);
        assert_eq!(body.root(), root);
    }

    /// Binds `name` to a pattern of the body, and returns both.
    fn binding(builder: &mut BodyBuilder, name: &str) -> (PatId, ExprId) {
        let pat = builder.alloc_pat(Pat::Bind(Name::new(name)));
        let path = builder.intern_path(PathData::ident(Name::new(name), PathAnchor::Binding(pat)));

        (pat, builder.alloc_expr(Expr::Path(path)))
    }

    #[test]
    fn a_lambda_captures_the_bindings_of_the_enclosing_body_it_reads() {
        // `fun f(x: Int): Int = fn(y) => x + y + x`: the body reads the outer `x` twice and
        // its own `y`, so what it captures is `x`, written once.
        let mut builder = BodyBuilder::new();
        let (x, x_expr) = binding(&mut builder, "x");
        let (y, y_expr) = binding(&mut builder, "y");
        let first = builder.alloc_expr(Expr::Binary {
            lhs: x_expr,
            op: BinaryOp::Add,
            rhs: y_expr,
        });
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: first,
            op: BinaryOp::Add,
            rhs: x_expr,
        });

        assert_eq!(builder.captures(sum, &[y]), [x]);
    }

    #[test]
    fn a_binding_the_lambda_makes_is_not_captured() {
        // `fn(y) => x + (let x = 1 in x)`: the `let` shadows the outer `x`, and only the `x`
        // written before it is captured.
        let mut builder = BodyBuilder::new();
        let (outer, outer_expr) = binding(&mut builder, "x");
        let (inner, inner_expr) = binding(&mut builder, "x");
        let one = builder.alloc_expr(Expr::Literal(Literal::Int(1)));
        let bound = builder.alloc_expr(Expr::Let {
            pat: inner,
            expr: one,
            body: inner_expr,
        });
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: outer_expr,
            op: BinaryOp::Add,
            rhs: bound,
        });

        assert_eq!(builder.captures(sum, &[]), [outer]);
    }

    #[test]
    fn a_nested_lambda_is_a_value_and_not_a_body_of_the_outer_one() {
        // `fn(x) => fn(y) => x + z`: the inner lambda captures the `x` of the outer one and
        // the `z` of the enclosing body; the outer one captures only `z`.
        let mut builder = BodyBuilder::new();
        let (x, x_expr) = binding(&mut builder, "x");
        let (y, _) = binding(&mut builder, "y");
        let (z, z_expr) = binding(&mut builder, "z");
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: x_expr,
            op: BinaryOp::Add,
            rhs: z_expr,
        });
        let inner = builder.alloc_expr(Expr::Lambda {
            params: vec![LambdaParam { pat: y, ty: None }],
            body: sum,
            captures: builder.captures(sum, &[y]),
        });

        assert_eq!(builder.captures(sum, &[y]), [x, z]);
        assert_eq!(builder.captures(inner, &[x]), [z]);
    }

    #[test]
    fn a_local_function_is_not_part_of_what_the_enclosing_body_captures() {
        // `local fun add(y) = x + y in add(z)`: a function declared inside a body is given its
        // own parameters only, so what the body of the item reads of the enclosing body is not
        // free in the body that declares it --- the lowering reports such a read --- and what
        // the `local` makes free is what the expression after the `in` reads.
        let mut builder = BodyBuilder::new();
        let (_, x_expr) = binding(&mut builder, "x");
        let (y, y_expr) = binding(&mut builder, "y");
        let (z, z_expr) = binding(&mut builder, "z");
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: x_expr,
            op: BinaryOp::Add,
            rhs: y_expr,
        });
        let item = builder.declare_local_function(LocalFunctionData {
            name: Name::new("add"),
            signature: Signature::default(),
            params: vec![y],
        });
        builder.set_local_function_root(item, sum);

        let callee = builder.intern_path(PathData::ident(
            Name::new("add"),
            PathAnchor::Local(LocalDefId::Function(item)),
        ));
        let callee = builder.alloc_expr(Expr::Path(callee));
        let call = builder.alloc_expr(Expr::Call {
            callee,
            args: vec![z_expr],
            dictionaries: Vec::new(),
        });
        let local = builder.alloc_expr(Expr::Local {
            items: vec![LocalDefId::Function(item)],
            body: call,
        });

        assert_eq!(builder.captures(local, &[]), [z]);
    }
}
