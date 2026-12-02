//! The inside of a function: its parameters, the names it binds, and its expressions.
//!
//! A body is lowered from the declaration it is written in and nothing else, together with
//! the names of the module it is in: the paths of a body that name a binding of the body are
//! anchored here, because only the body knows its own names, and the rest are anchored
//! against the names of the module.

use mlkc_hir_def::{
    AdtData, Attributes, BinaryOp, BodyBuilder, BodySourceMap, ConstraintListData, ConstructorData,
    DeriveData, Expr, ExprId, FieldData, IfArm, ItemKind, ItemTree, LambdaParam, Literal,
    LocalAdtData, LocalAdtId, LocalDefId, LocalFunctionData, LocalImplAssocData, LocalImplData,
    LocalImplId, LocalImplMemberData, LocalMemberId, MatchArm, Name, Namespace, Pat, PatArg, PatId,
    PathAnchor, PathData, TypeParameterData, TypeRef, UnaryOp, Visibility,
};
use mlkc_intern::Interned;
use mlkc_rowan::{AstNode, AstSeparatedList};
use mlkc_span::Span;
use mlkc_syntax::{
    AdtDecl, AnyParameter, BinExpr, CallExpr, DeriveEntry, DerivingClause, Expr as ExprSyntax,
    FieldExpr, FunDecl, IfArm as IfArmSyntax, IfExpr as IfExprSyntax, ImplBody as ImplBodySyntax,
    ImplDecl, ImplMember as ImplMemberSyntax, LambdaExpr as LambdaExprSyntax, LetExpr,
    Literal as LiteralSyntax, LocalExpr as LocalExprSyntax, MatchArm as MatchArmSyntax,
    MatchExpr as MatchExprSyntax, ModuleItem, Pat as PatSyntax, Path as PathSyntax, PathExpr,
    PatternArgument, PipeExpr, PlaceholderExpr, SyntaxKind, SyntaxNode, SyntaxToken, TextRange,
    TextSize, UfcsCall, UnaryExpr, inner_string_text,
};
use mlkc_vfs::FileId;

use crate::{
    LoweredBody, LoweringDiag, LoweringError, data, decl, pat, path,
    syntax::{name, span},
    ty,
};

/// Lowers the body of `decl`, a function of the module `tree` describes, or nothing if the
/// declaration declares no body.
pub(crate) fn lower(tree: &ItemTree, decl: &FunDecl, scoped: &[Name]) -> Option<LoweredBody> {
    // A function that declares no body of its own has none: what it is is its signature, and a
    // caller that gets nothing does not have to tell the absence of a body from a missing
    // expression inside one.
    let body = decl.body()?;

    let mut lowering = BodyLowering {
        tree,
        scoped,
        builder: BodyBuilder::new(),
        names: Vec::new(),
        local_context: Vec::new(),
        outer: None,
        pipes: 0,
        pipe: None,
        diagnostics: Vec::new(),
        source_map: BodySourceMap::default(),
    };

    lowering.parameters(decl);

    // A body whose expression is not there is what the parser reported; the parameters of the
    // function are read, and the body holds a missing expression.
    let root = lowering.optional(body.expr().ok());
    lowering.builder.set_root(root);

    let BodyLowering {
        builder,
        mut diagnostics,
        source_map,
        ..
    } = lowering;

    // The names the types written in the body are rooted at: a type is read where a type belongs,
    // so a name of the module, an import of it, or a project is what one may be rooted at, and
    // a name that is none of them is what the module is told about ([`path::unresolved`]). A
    // name the function binds as a type parameter is a type variable, not a name of the module.
    let mut names = Vec::new();
    let mut bound = Vec::new();

    if let Some(parameters) = decl.type_parameters() {
        for parameter in parameters
            .parameters()
            .iter()
            .filter_map(|parameter| parameter.ok())
        {
            bound.push(name(parameter.name()));
        }
    }

    path::written_names(body.syntax(), &bound, &mut names);

    // A member of the class or the impl the body belongs to, and a constraint binder of the
    // declaration, are names of the body and not of the module: the body names its siblings
    // directly, and a binder names a dictionary it reads members through ([ADR-0036],
    // [ADR-0037]).
    //
    // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    names.retain(|written| !scoped.contains(&written.name));

    // A type the body declares is not a name of the module: a signature, a field type, or an
    // annotation of a lambda that names one is answered for by the block, and the block is what
    // the check reads ([ADR-0035]).
    //
    // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    let declared_types: Vec<Name> = builder
        .local_adts()
        .iter()
        .map(|(_, data)| data.name.clone())
        .collect();

    names.retain(|written| !declared_types.contains(&written.name));

    diagnostics.extend(path::unresolved(&names, tree, tree.module().0));

    // A reader reads a body from its top, and what lowering found is read the same way: the
    // rules are checked in the order the expressions are walked, and the mistakes are ordered by
    // where they are written rather than by when they were found.
    diagnostics.sort_by_key(|diagnostic| diagnostic.span().range.start());

    Some(LoweredBody {
        body: builder.finish(tree.scope()),
        diagnostics,
        source_map,
    })
}

/// The lowering of one body.
struct BodyLowering<'a> {
    /// The surface of the module the body is in, which a path of the body is anchored against.
    tree: &'a ItemTree,
    /// The names the body knows that are not names of the module: the members of the class or
    /// the impl the body belongs to, and the constraint binders of the declaration.
    scoped: &'a [Name],
    builder: BodyBuilder,
    /// The names the body declares, the innermost last, with what each of them denotes: a
    /// binding the body made, or a function declared inside it.
    names: Vec<(Name, PathAnchor)>,
    /// The names of the context binders of the `local` block whose items are being lowered.
    ///
    /// A binder is not a value and has no anchor of its own: it is a name an entry of a
    /// dictionary list and a qualified call are rooted at ([ADR-0037]), so the lowering keeps
    /// it quiet and the check is what reads it.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    local_context: Vec<Name>,
    /// The environment of the function declared in a `local` that is being lowered, if one is:
    /// the height the names of the function itself start at, and the name of the function.
    ///
    /// A function declared inside a body is given its own parameters only: a binding below the
    /// height is a name of the body that declares the function, and the body of the function may
    /// not read one.
    outer: Option<(usize, Name)>,
    /// How many pipelines the body has lowered, which is what numbers the bindings of them.
    pipes: usize,
    /// The value the innermost pipeline passes, if one is being read: the name the binding of
    /// it is under, and the pattern that binds it. A `_` among the arguments of a step is that
    /// binding, and a `_` written anywhere else is not a value.
    pipe: Option<(Name, PatId)>,
    diagnostics: Vec<LoweringDiag>,
    /// Where each node of the body is written, read as the node is made.
    source_map: BodySourceMap,
}

impl BodyLowering<'_> {
    /// Lowers the parameters of the function into patterns of its body.
    ///
    /// A parameter is a pattern and a type in the signature of the function, and a binding of
    /// its body: the pattern is what the body receives the argument as, and the signature is
    /// what a caller reads. A pattern that binds no name --- the wildcard, or one the parser
    /// could not read --- binds nothing, and the argument is not reachable from the body.
    fn parameters(&mut self, decl: &FunDecl) {
        for parameter in decl::parameters(decl) {
            let (pat, names) = self.pattern(parameter.as_ref().and_then(|it| it.pat().ok()));

            self.builder.push_param(pat);
            self.names.extend(
                names
                    .into_iter()
                    .map(|(name, bound)| (name, PathAnchor::Binding(bound))),
            );
        }
    }

    /// Lowers one expression.
    ///
    /// The range of the syntax is read as the node is made: this is the one place that knows
    /// which expression a node of the syntax became, which is what a host marks a buffer by.
    fn expr(&mut self, expr: &ExprSyntax) -> ExprId {
        let id = match expr {
            ExprSyntax::Literal(literal) => self.literal(literal),
            ExprSyntax::PathExpr(path) => self.path_expr(path),
            ExprSyntax::CallExpr(call) => self.call(call),
            ExprSyntax::UfcsCall(call) => self.ufcs_call(call),
            ExprSyntax::FieldExpr(field) => self.field_expr(field),
            ExprSyntax::UnaryExpr(unary) => self.unary_expr(unary),
            ExprSyntax::BinExpr(binary) => self.binary(binary),
            ExprSyntax::PipeExpr(pipe) => self.pipe_expr(pipe),
            ExprSyntax::PlaceholderExpr(place) => self.placeholder(place),
            ExprSyntax::IfExpr(if_expr) => self.if_expr(if_expr),
            ExprSyntax::LetExpr(let_expr) => self.let_expr(let_expr),
            ExprSyntax::LambdaExpr(lambda) => self.lambda_expr(lambda),
            ExprSyntax::LocalExpr(local) => self.local_expr(local),
            ExprSyntax::MatchExpr(match_expr) => self.match_expr(match_expr),
            // A parenthesized expression is the expression it holds: how the source is
            // grouped is the parser's business, and what it hands over is a tree already.
            ExprSyntax::ParenExpr(paren) => self.optional(paren.expr().ok()),
            ExprSyntax::BogusExpr(_) => self.missing(),
        };

        self.source_map
            .set_expr(id, expr.syntax().text_trimmed_range());

        id
    }

    /// Lowers an expression the syntax may not hold.
    fn optional(&mut self, expr: Option<ExprSyntax>) -> ExprId {
        match expr {
            Some(expr) => self.expr(&expr),
            None => self.missing(),
        }
    }

    /// An expression that is not there.
    fn missing(&mut self) -> ExprId {
        self.builder.alloc_expr(Expr::Missing)
    }

    /// Lowers an expression that names something by a path.
    fn path_expr(&mut self, expr: &PathExpr) -> ExprId {
        // A path that is not there is what a broken declaration holds: the expression is one
        // the body cannot read, and the parse is what reported the mistake.
        let Ok(path) = expr.path() else {
            return self.missing();
        };

        self.path_of(&path)
    }

    /// Lowers a path into the expression that names what the path names.
    ///
    /// A path is what a value is named by, and the callee of a call written with an arrow is
    /// a path outside an expression: a caller that holds one reads it here, and is handed an
    /// expression written where the path is.
    fn path_of(&mut self, path: &PathSyntax) -> ExprId {
        let written = path.syntax().text_trimmed_range();
        let data = self.path_data(path);
        let id = self.builder.intern_path(data);

        let expr = self.builder.alloc_expr(Expr::Path(id));
        self.source_map.set_expr(expr, written);

        expr
    }

    /// The path of an expression, anchored to what the body can tell of it.
    ///
    /// A path of one name is a name of the body if the body binds one --- a parameter or
    /// a `let` is what a bare name denotes --- and otherwise a name of the module, read where
    /// a value belongs. A path of several names is a path of the module: what its root denotes
    /// is what the names after it are names inside, and nothing a body binds has names inside
    /// it. A path rooted at a project is none of a body's business either: what the keyword
    /// names is the project the module is written in, and a name is read against what the
    /// module may name, which is the scope of the module as much as the body's own bindings.
    ///
    /// A path the body can give no meaning to at all is what the body reports: a name that is
    /// no binding of it, no name of the module, and no project the module may name is a name
    /// nothing denotes ([`BodyLowering::report_unresolved`]).
    fn path_data(&mut self, path: &PathSyntax) -> PathData {
        let data = self.anchored_path(path);

        if let Some(name) = data.root.name()
            && matches!(data.anchor, PathAnchor::Unresolved)
        {
            self.report_unresolved(path, name);
        }

        data
    }

    /// The path of a path written in the body, anchored to what the body can tell of it.
    ///
    /// The anchor is the root of the path: a binding of the body, a name of the module, or the
    /// project. A path whose root nothing denotes is left unresolved, and whether that is
    /// a mistake is what the caller decides: an expression reports it, and a constructor path
    /// leaves it for the stage that holds the names of the module.
    fn anchored_path(&mut self, path: &PathSyntax) -> PathData {
        let mut data = path::data(path, self.file(), &mut self.diagnostics);

        // What the root of the path denotes is already decided when it is the project, and a
        // root that is not a name is what a broken path is read with.
        if matches!(data.anchor, PathAnchor::Project(_)) {
            return data;
        }

        let Some(name) = data.root.name() else {
            return data;
        };

        let anchor = match data.segments.as_slice() {
            [] => self.anchor(path, name),
            // A qualified path is a path of the module, or a path into a data type the block
            // declares: `Box::Ctor` and `Box::label` read the names inside the local data type
            // ([ADR-0035]). Nothing else a body declares has names inside it.
            //
            // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
            _ => {
                let local = self.names.iter().rev().find(|(declared, anchor)| {
                    declared == name && matches!(anchor, PathAnchor::Local(LocalDefId::Data(_)))
                });

                match local {
                    Some((_, anchor)) => anchor.clone(),
                    None => {
                        // A qualified path is a constructor path, or the path of a module: a
                        // name the module declares as a type wins over an import of the same
                        // name, which is the rule a written type already follows (`Ordering::Less`
                        // is the module's own data type, not the prelude's). A module name falls
                        // through to the namespace a path to a module is read in. A class is not
                        // a type here: `Show::show` stays unresolved, and the check reads it as
                        // a method of the class.
                        let anchor = self.tree.scope().anchor(name, Namespace::Ty);

                        if matches!(anchor, PathAnchor::Unresolved) {
                            self.tree.scope().anchor(name, Namespace::Module)
                        } else {
                            anchor
                        }
                    },
                }
            },
        };
        data.anchor = anchor;

        data
    }

    /// Reports the name a path is rooted at when nothing the body knows denotes it.
    ///
    /// A name an expression is written with is a binding of the body, a name of the module, or
    /// the name of a project the module may name ([`path::names_a_name`]). A name the module
    /// knows in another namespace is a mistake of its own, which the stage that holds the scopes
    /// reads, and so is the name of a binding a path goes on after: what the names after a name
    /// denote is a name *inside* what it denotes, which the language has yet to have. What is
    /// reported here is a name that is not there at all, which the module alone decides
    /// ([ADR-0004]).
    ///
    /// [adr-0004]: ../../docs/adr/0004-module-system.md
    fn report_unresolved(&mut self, path: &PathSyntax, name: &Name) {
        if self.declares(name)
            || self.scoped.contains(name)
            || self.local_context.contains(name)
            || self.tree.has_constructor(name)
            || path::names_a_name(self.tree, name)
        {
            return;
        }

        // A path the parser could not read has no name where it is rooted, and the parse is what
        // a reader is told about it.
        let Some(written) = path::root_name(path) else {
            return;
        };

        let error = LoweringError::UnresolvedName { name: name.clone() };
        let diagnostic = LoweringDiag::new(error, span(self.file(), &written.node));

        self.diagnostics.push(diagnostic);
    }

    /// The value a string literal holds, with the escapes of the language decoded.
    ///
    /// An escape the language has no meaning for is what a reader is told about, and what the
    /// module wrote stands for the value there: a literal that holds one is read as far as it
    /// can be read, and the rest of it is its value.
    fn string_value(&mut self, token: &SyntaxToken) -> String {
        // What a literal holds is the text between its quotes, which the syntax of the
        // language reads; the range of that text is where the escapes are in the file.
        let body = inner_string_text(token);
        let range = body.source_range(token.text_trimmed_range());

        let mut value = String::with_capacity(body.len().into());
        let mut characters = body.char_indices();

        while let Some((at, character)) = characters.next() {
            if character != '\\' {
                value.push(character);
                continue;
            }

            // A literal the lexer could not close ends at a backslash: it is not an escape
            // of anything, and it is kept as the text it is.
            let Some((_, escaped)) = characters.next() else {
                value.push(character);
                break;
            };

            match escape(escaped) {
                Some(character) => value.push(character),
                None => {
                    // What the module wrote stands for the value where the language has no
                    // escape: the text keeps the sequence, and a reader is told about it.
                    let sequence = format!("\\{escaped}");
                    let start = range.start() + offset(at);
                    let error = LoweringError::UnknownEscape {
                        escape: sequence.clone(),
                    };
                    let diagnostic = LoweringDiag::new(
                        error,
                        Span::new(self.file(), TextRange::at(start, TextSize::of(&sequence))),
                    );

                    self.diagnostics.push(diagnostic);
                    value.push_str(&sequence);
                },
            }
        }

        value
    }

    /// Lowers a call: the callee, the dictionaries it supplies, and the arguments in the order
    /// they are written ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn call(&mut self, call: &CallExpr) -> ExprId {
        let callee = self.optional(call.function().ok());
        let args = call
            .arguments()
            .syntax()
            .children()
            .filter_map(ExprSyntax::cast)
            .map(|arg| self.expr(&arg))
            .collect();
        let dictionaries =
            decl::dictionaries(call.dictionaries(), self.file(), &mut self.diagnostics);

        self.builder.alloc_expr(Expr::Call {
            callee,
            args,
            dictionaries,
        })
    }

    /// Lowers a call written with the receiver before the callee: `receiver->function(a)`.
    ///
    /// The spelling means the call `function(receiver, a)`: the receiver is the first
    /// argument, and the callee is the path written after the arrow. The arrow is a spelling
    /// and
    /// stops here — what the HIR holds is the call it means — while the receiver and the
    /// arguments keep the places they are written at.
    fn ufcs_call(&mut self, call: &UfcsCall) -> ExprId {
        let receiver = self.optional(call.receiver().ok());
        let callee = match call.callee() {
            Ok(path) => self.path_of(&path),
            Err(_) => self.missing(),
        };

        let mut args = vec![receiver];
        args.extend(
            call.arguments()
                .syntax()
                .children()
                .filter_map(ExprSyntax::cast)
                .map(|arg| self.expr(&arg)),
        );
        let dictionaries =
            decl::dictionaries(call.dictionaries(), self.file(), &mut self.diagnostics);

        self.builder.alloc_expr(Expr::Call {
            callee,
            args,
            dictionaries,
        })
    }

    /// Lowers a field read: the value, and the name of the field.
    ///
    /// The field is not resolved here: what fields the type of the value has is what the type
    /// is, and the name is kept as the module wrote it, for the stage that holds the types.
    fn field_expr(&mut self, expr: &FieldExpr) -> ExprId {
        let receiver = self.optional(expr.receiver().ok());
        let field = name(expr.field());

        self.builder.alloc_expr(Expr::Field { receiver, field })
    }

    /// Lowers a pipeline: the value, the binding the lowering makes up for it, and the call
    /// the step is.
    ///
    /// What the spelling means is `let v = x in f(a, v)`: the value is bound before the call,
    /// and every `_` among the arguments of the call is the binding. The binding is a node the
    /// lowering makes up --- under a name no module can write --- and what it binds is the
    /// value, which is written on the left, so that is the piece of the text it reads as.
    fn pipe_expr(&mut self, pipe: &PipeExpr) -> ExprId {
        let value = self.optional(pipe.lhs().ok());

        let name = self.pipeline_name();
        let pat = self.builder.alloc_pat(Pat::Bind(name.clone()));

        if let Some(written) = self.source_map.expr(value) {
            self.source_map.set_pat(pat, written);
        }

        // The step is read with the binding in scope: a `_` among the arguments of its call is
        // the value the pipeline passes, and a step written inside the arguments of another
        // one binds its own value. The binding is a name of the body the step is written in, and
        // it is held with the other names of the body for as long as the step is read.
        let outer = self.pipe.replace((name.clone(), pat));
        let mark = self.names.len();
        self.names.push((name, PathAnchor::Binding(pat)));

        let step = self.optional(pipe.step().ok());

        self.names.truncate(mark);
        self.pipe = outer;

        self.builder.alloc_expr(Expr::Let {
            pat,
            expr: value,
            body: step,
        })
    }

    /// The name of the binding of the next pipeline: a name no module can write.
    ///
    /// A binding the lowering makes up is not a name a reader wrote, and a name a module could
    /// write is a name it could also use. The binding of a pipe is under the namespace of the
    /// compiler instead --- `<mlkc@pipeline-0>` --- and what a name is made of is letters,
    /// digits, `_` and `-`: the brackets, the `@` and the number are what say that the lowering
    /// wrote the name, and which pipeline of the body the binding belongs to.
    fn pipeline_name(&mut self) -> Name {
        let name = Name::new(&format!("<mlkc@pipeline-{}>", self.pipes));

        self.pipes += 1;

        name
    }

    /// Lowers a `_`: a reference to the value the innermost pipeline passes.
    ///
    /// A place is where that value goes, and what it is is the binding the step bound: a path
    /// of one name --- the name the lowering gave the binding --- anchored to the pattern that
    /// binds it. The place itself says nothing else, and the expression it becomes reads as the
    /// `_` it stands for, which is what a host marks for it.
    ///
    /// The binding a place stands for is a binding of the body, and a function declared in
    /// a `local` may not read one: a `_` in the body of one that names the value of a pipeline
    /// the enclosing body wrote is reported like any other outer name
    /// ([`BodyLowering::report_outer_binding`]).
    fn placeholder(&mut self, place: &PlaceholderExpr) -> ExprId {
        // A `_` is a value only among the arguments of a step, and one written anywhere else
        // is what the parser reported: a tree that holds one has no binding for it to be.
        let Some((name, pat)) = self.pipe.clone() else {
            return self.missing();
        };

        let index = self
            .names
            .iter()
            .position(|(_, anchor)| matches!(anchor, PathAnchor::Binding(bound) if *bound == pat));

        if let Some((height, function)) = self.outer.clone()
            && index.is_some_and(|index| index < height)
        {
            let written = span(self.file(), place.syntax());
            self.report_outer_binding(written, &function, None);
        }

        let path = self
            .builder
            .intern_path(PathData::ident(name, PathAnchor::Binding(pat)));

        self.builder.alloc_expr(Expr::Path(path))
    }

    /// Lowers a sign written in front of an expression.
    fn unary_expr(&mut self, unary: &UnaryExpr) -> ExprId {
        let operator = unary
            .operator_token()
            .ok()
            .and_then(|token| unary_operator(token.kind()));

        let Some(op) = operator else {
            // A unary expression is built around the sign that was read, so a tree without
            // one is not a tree the parser makes: a reader of the HIR is handed a missing
            // expression rather than a sign the source does not have.
            return self.missing();
        };

        let operand = self.optional(unary.operand().ok());

        self.builder.alloc_expr(Expr::Unary { op, operand })
    }

    /// Lowers a binary operation.
    fn binary(&mut self, binary: &BinExpr) -> ExprId {
        let operator = binary
            .operator_token()
            .ok()
            .and_then(|token| operator(token.kind()));

        let Some(op) = operator else {
            // A binary expression is built around the operator that was read, so a tree
            // without one is not a tree the parser makes: a reader of the HIR is handed a
            // missing expression rather than an operation the source does not have.
            return self.missing();
        };

        let lhs = self.optional(binary.lhs().ok());
        let rhs = self.optional(binary.rhs().ok());

        self.builder.alloc_expr(Expr::Binary { lhs, op, rhs })
    }

    /// Lowers an `if`: the condition, the expression it selects, the `elif` arms written after
    /// it, and the expression selected when no condition holds.
    ///
    /// Nothing of the spelling is kept but the choices: every part is an expression, and what
    /// a value is chosen by is a question about types, which the HIR does not answer.
    fn if_expr(&mut self, if_expr: &IfExprSyntax) -> ExprId {
        let cond = self.optional(if_expr.condition().ok());
        let then_ = self.optional(if_expr.then_branch().ok());
        let arms = if_expr
            .arms()
            .syntax()
            .children()
            .filter_map(IfArmSyntax::cast)
            .map(|arm| {
                IfArm {
                    cond: self.optional(arm.condition().ok()),
                    body: self.optional(arm.body().ok()),
                }
            })
            .collect();
        let otherwise = if_expr
            .else_branch()
            .map(|branch| self.optional(branch.expr().ok()));

        self.builder.alloc_expr(Expr::If {
            cond,
            then_,
            arms,
            otherwise,
        })
    }

    /// Lowers a `match`: the value, and the arms in the order they are written.
    ///
    /// The value is lowered before the patterns: what an arm binds is visible in the body of
    /// that arm and nowhere else, so the names are added for the body of the arm and taken back
    /// after it. The patterns themselves are lowered before the names they bind are in scope,
    /// which is what a binding is not one of itself.
    fn match_expr(&mut self, match_expr: &MatchExprSyntax) -> ExprId {
        let scrutinee = self.optional(match_expr.scrutinee().ok());
        let mut arms = Vec::new();

        for arm in match_expr
            .arms()
            .syntax()
            .children()
            .filter_map(MatchArmSyntax::cast)
        {
            let (pat, names) = self.pattern(arm.pat().ok());

            let mark = self.names.len();
            self.names.extend(
                names
                    .into_iter()
                    .map(|(name, bound)| (name, PathAnchor::Binding(bound))),
            );
            let body = self.optional(arm.body().ok());
            self.names.truncate(mark);

            arms.push(MatchArm { pat, body });
        }

        self.builder.alloc_expr(Expr::Match { scrutinee, arms })
    }

    /// Lowers a `let`: the pattern it binds, the expression it is bound to, and the body the
    /// binding is visible in.
    fn let_expr(&mut self, let_expr: &LetExpr) -> ExprId {
        // The pattern is lowered before the expression it is bound to, and the names it binds
        // are added to the body only for the expression they are visible in:
        // a binding is not one of itself.
        let (pat, names) = self.pattern(let_expr.pat().ok());
        let expr = self.optional(let_expr.expr().ok());

        let mark = self.names.len();
        self.names.extend(
            names
                .into_iter()
                .map(|(name, bound)| (name, PathAnchor::Binding(bound))),
        );
        let body = self.optional(let_expr.body().ok());
        self.names.truncate(mark);

        self.builder.alloc_expr(Expr::Let { pat, expr, body })
    }

    /// Lowers a lambda: the parameters it binds, the body it computes, and the bindings of the
    /// enclosing body its body reads --- what the lambda captures.
    ///
    /// A parameter is the parameter of a function declaration: a pattern, and the type it takes
    /// where one is written. The parameters are the names the body binds: they are pushed for
    /// the body the way the pattern of a `let` is pushed for the expression after it, and taken
    /// back after it, so that a name of the enclosing body stays what it is outside the lambda.
    /// What the body reads of the enclosing body is what the lambda carries as its environment,
    /// which is what [`BodyBuilder::captures`] works out ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    fn lambda_expr(&mut self, lambda: &LambdaExprSyntax) -> ExprId {
        let file = self.file();
        let mut params = Vec::new();
        let mut bound = Vec::new();

        for parameter in lambda.parameters().syntax().children() {
            // A parameter the parser could not read at all is one of them, and `None` stands
            // for it, as it does among the parameters of a function declaration: the arity is
            // what the module wrote, and the pattern of the broken one is not there.
            let parameter = match AnyParameter::cast(parameter) {
                Some(AnyParameter::Parameter(parameter)) => Some(parameter),
                Some(AnyParameter::BogusParameter(_)) | None => None,
            };

            let (pat, names) = self.pattern(parameter.as_ref().and_then(|it| it.pat().ok()));
            let ty = parameter.as_ref().and_then(|parameter| {
                parameter.type_annotation().map(|annotation| {
                    ty::type_ref(annotation.ty().ok(), file, &mut self.diagnostics)
                })
            });

            params.push(LambdaParam { pat, ty });
            bound.extend(
                names
                    .into_iter()
                    .map(|(name, bound)| (name, PathAnchor::Binding(bound))),
            );
        }

        let mark = self.names.len();
        self.names.extend(bound);

        let body = self.optional(lambda.body().ok());

        self.names.truncate(mark);

        let pats: Vec<PatId> = params.iter().map(|param| param.pat).collect();
        let captures = self.builder.captures(body, &pats);

        self.builder.alloc_expr(Expr::Lambda {
            params,
            body,
            captures,
        })
    }

    /// Lowers a `local`: the items it declares, and the expression they are visible in.
    ///
    /// The items are the items of a module written where a value belongs ([`ModuleItem`]):
    /// a function declared here is an entity of the enclosing body ([ADR-0010]), and what it is
    /// made of --- its signature, the patterns of its parameters, its root --- is read from the
    /// body, with the expressions of it living in the arenas of the body that wrote it
    /// ([ADR-0003]).
    ///
    /// Every name is added before a body is lowered: an item sees the items written next to it
    /// and itself, which is what a function that calls itself is written with.
    ///
    /// A function declared here is given its own parameters only: the environment of the item is
    /// the height its own names start at, and a path of its body that names a binding below it is
    /// what the body may not read ([`BodyLowering::report_outer_binding`]).
    ///
    /// [ADR-0003]: ../../docs/adr/0003-id-based-ir.md
    /// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
    fn local_expr(&mut self, local: &LocalExprSyntax) -> ExprId {
        let file = self.file();
        let mark = self.names.len();
        let mut declared = Vec::new();
        let mut items = Vec::new();

        // The items are read before the body of any of them: a name is visible in the whole of
        // the `local`, and not only after the item that declares it.
        for node in local.items().syntax().children() {
            let Some(item) = ModuleItem::cast(node) else {
                continue;
            };

            // The items are the items of a module, and the language does not hold all of them
            // inside a body yet: a function is what a `local` declares today, and the rest is
            // what a reader is told about.
            let decl = match item {
                ModuleItem::FunDecl(decl) => decl,
                ModuleItem::AdtDecl(decl) => {
                    if let Some((id, generated)) = self.local_adt(&decl) {
                        items.push(LocalDefId::Data(id));
                        items.extend(generated.into_iter().map(LocalDefId::Impl));
                    }

                    continue;
                },
                ModuleItem::ClassDecl(decl) => {
                    self.report_unread_local_item(ItemKind::Class, decl.syntax());
                    continue;
                },
                ModuleItem::ImplDecl(decl) => {
                    if let Some(id) = self.local_impl(&decl) {
                        items.push(LocalDefId::Impl(id));
                    }

                    continue;
                },
                ModuleItem::TypeAliasDecl(decl) => {
                    self.report_unread_local_item(ItemKind::Alias, decl.syntax());
                    continue;
                },
                ModuleItem::UseDecl(decl) => {
                    self.report_unread_local_item(ItemKind::Use, decl.syntax());
                    continue;
                },
                // An item the parser could not read is what the parse reported, and the HIR
                // holds what the module does say: a broken item says nothing.
                ModuleItem::BogusDecl(_) => continue,
            };

            let name = name(decl.name());

            // The attributes and the visibility of a declaration are read on the items of
            // a module, and a function declared inside a body carries none the language reads.
            self.local_function_modifiers(&decl, &name);

            let mut signature = decl::signature(&decl, file, &mut self.diagnostics);
            decl::reject_impl_types(&decl, &name, &mut signature, file, &mut self.diagnostics);
            let mut params = Vec::new();
            let mut bound = Vec::new();

            for parameter in decl::parameters(&decl) {
                let (pat, names) = self.pattern(parameter.as_ref().and_then(|it| it.pat().ok()));
                params.push(pat);
                bound.extend(
                    names
                        .into_iter()
                        .map(|(name, bound)| (name, PathAnchor::Binding(bound))),
                );
            }

            // A function declared inside a body is not implemented elsewhere, the way a function
            // of a module may be: a `local` is where its body is, and one without a body is
            // a declaration nothing implements.
            if decl.body().is_none() {
                let error = LoweringError::LocalFunctionWithoutBody { name: name.clone() };
                let diagnostic = LoweringDiag::new(error, span(file, decl.syntax()));
                self.diagnostics.push(diagnostic);
            }

            let id = self.builder.declare_local_function(LocalFunctionData {
                name: name.clone(),
                signature,
                params,
            });

            self.names
                .push((name.clone(), PathAnchor::Local(LocalDefId::Function(id))));
            declared.push((id, decl, bound, name));
            items.push(LocalDefId::Function(id));
        }

        // The body of an item is lowered with the parameters of the item in scope, and with the
        // environment of the item fixed: a binding below the height where its own names start is
        // a name of the enclosing body, which the body of the item may not read.
        for (id, decl, bound, name) in declared {
            let height = self.names.len();
            let outer = self.outer.replace((height, name));

            self.names.extend(bound);
            let root = self.optional(decl.body().and_then(|body| body.expr().ok()));
            self.names.truncate(height);

            self.outer = outer;
            self.builder.set_local_function_root(id, root);
        }

        let body = self.optional(local.body().ok());
        self.names.truncate(mark);

        self.builder.alloc_expr(Expr::Local { items, body })
    }

    /// Lowers a data type declared inside a `local` block ([ADR-0035]).
    ///
    /// The shape of the declaration is the shape of a module data type: parameters and kinds,
    /// header fields, constructors, and a short form that writes one constructor named after
    /// the type. What the block changes is what the shape means outside the declaration:
    /// the block is the whole visibility, so `pub` reaches nothing and the type has no type
    /// pattern, and a `private` on a constructor is a modifier that says nothing ([ADR-0035]).
    ///
    /// The name of the data type and the names of its constructors are names of the block:
    /// a path rooted at one is anchored to the local data type, and the check reads what the
    /// path names inside it ([ADR-0038]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn local_adt(&mut self, decl: &AdtDecl) -> Option<(LocalAdtId, Vec<LocalImplId>)> {
        let file = self.file();
        let data_name = name(decl.name());

        self.local_adt_modifiers(decl, &data_name);

        let parameters = self.local_data_parameters(decl, &data_name);
        let shape = data::shape(decl, Visibility::Public, true, file, &mut self.diagnostics);
        let derives = decl
            .deriving()
            .map_or_else(Vec::new, |clause| self.local_derives(&clause, &data_name));

        let constructor_names: Vec<Name> = shape
            .constructors
            .iter()
            .map(|constructor| constructor.name.clone())
            .collect();
        let constructors: Vec<ConstructorData> = shape
            .constructors
            .iter()
            .map(|constructor| {
                ConstructorData {
                    primary: constructor.name == data_name,
                    name: constructor.name.clone(),
                    visibility: constructor.visibility,
                    fields: constructor
                        .fields
                        .iter()
                        .map(|field| field.data.clone())
                        .collect(),
                }
            })
            .collect();

        let header: Vec<FieldData> = shape.header.into_iter().map(|field| field.data).collect();
        let data = LocalAdtData {
            name: data_name.clone(),
            parameters: parameters.clone(),
            fields: header.clone(),
            constructors: constructors.clone(),
            derives: derives.clone(),
        };

        let id = self.builder.declare_local_adt(data);

        // The type's name is a name of the block, and so is the name of every constructor:
        // a value of a constructor is written by its bare name or after the type's, and both
        // are paths rooted at the data type, which the check reads ([ADR-0035]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        self.names
            .push((data_name.clone(), PathAnchor::Local(LocalDefId::Data(id))));

        for constructor in constructor_names {
            if constructor != data_name {
                self.names
                    .push((constructor, PathAnchor::Local(LocalDefId::Data(id))));
            }
        }

        // A derived impl of a local data type is a local impl of the same block: its body is
        // written into the arena of the body that declares it, and its name is a name of the
        // block ([ADR-0039]).
        //
        // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
        let declaration = AdtData {
            attributes: Attributes::default(),
            visibility: Visibility::Private,
            parameters: parameters.clone(),
            fields: header,
            constructors,
            open: false,
            type_pattern: false,
            derives: derives.clone(),
        };
        let mut generated = Vec::new();

        for derive in &derives {
            let shape = crate::derive::Derived {
                name: &data_name,
                data: &declaration,
                class: &derive.class,
                explicit: &derive.constraints.binders,
            };

            if !shape.is_supported() {
                if let Some(class) = shape.class_name() {
                    let error = LoweringError::UnsupportedDerive { class };
                    let diagnostic = LoweringDiag::new(error, span(file, decl.syntax()));

                    self.diagnostics.push(diagnostic);
                }

                continue;
            }

            let Some(member) = shape.member() else {
                continue;
            };
            let mlkc_hir_def::ImplMember::Function(function) = member.data else {
                continue;
            };
            let Some((root, params)) = shape.build(&mut self.builder) else {
                continue;
            };
            let mut constraints = ConstraintListData {
                binders: shape.context(),
                equations: derive.constraints.equations.clone(),
            };

            constraints
                .binders
                .extend(derive.constraints.binders.iter().cloned());

            let head = data::derive_head(&derive.class, &data_name, &parameters);
            let implementation = self.builder.declare_local_impl(LocalImplData {
                name: derive.name.clone(),
                parameters: parameters.clone(),
                head,
                constraints,
                associates: Vec::new(),
                members: vec![LocalImplMemberData {
                    index: 0,
                    name: member.name.clone(),
                    parameters: function.type_parameters.clone(),
                    signature: function.signature.clone(),
                    constraints: function.constraints.clone(),
                    params,
                }],
            });

            self.builder
                .set_local_member_root(LocalMemberId::new(implementation, 0), root);
            self.names.push((
                derive.name.clone(),
                PathAnchor::Local(LocalDefId::Impl(implementation)),
            ));
            generated.push(implementation);
        }

        Some((id, generated))
    }

    /// The deriving entries of a data type declared inside a body ([ADR-0039]).
    ///
    /// A derived impl of a local data type is a local impl of the same block, so a visibility
    /// on an entry says nothing and is a warning ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn local_derives(&mut self, clause: &DerivingClause, data: &Name) -> Vec<DeriveData> {
        let file = self.file();
        let mut derives = Vec::new();

        for entry in clause
            .entries()
            .syntax()
            .children()
            .filter_map(DeriveEntry::cast)
        {
            let implementation = name(entry.name());

            if let Some(token) = entry.visibility() {
                let error = LoweringError::LocalDeriveVisibility {
                    data: data.clone(),
                    implementation: implementation.clone(),
                };
                let diagnostic =
                    LoweringDiag::new(error, Span::new(file, token.text_trimmed_range()));

                self.diagnostics.push(diagnostic);
            }

            let class = ty::type_ref(entry.class().ok(), file, &mut self.diagnostics);
            let constraints = entry
                .constraints()
                .map_or_else(ConstraintListData::default, |list| {
                    decl::constraints_of(&list, file, &mut self.diagnostics)
                });

            derives.push(DeriveData {
                visibility: Visibility::Private,
                name: implementation,
                class,
                constraints,
            });
        }

        derives
    }

    /// Reports the attributes and the visibility a data type declared inside a body carries.
    ///
    /// What an attribute of the language says is about an item of a module, and what `pub`
    /// reaches is a module as well: a data type declared inside a body carries neither, and
    /// the block is its whole visibility ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn local_adt_modifiers(&mut self, decl: &AdtDecl, data: &Name) {
        let file = self.file();
        let mut known = Attributes::default();

        for attribute in decl::attributes(&decl.attributes()) {
            let attribute_name = name(attribute.name());

            // An attribute the language has is one that belongs to an item of a module; one it
            // has not is a name nothing knows, wherever it is written.
            let error = if known.insert(&attribute_name) {
                LoweringError::LocalDataAttribute {
                    data: data.clone(),
                    attribute: attribute_name,
                }
            } else {
                LoweringError::UnknownAttribute {
                    name: attribute_name,
                }
            };
            let diagnostic = LoweringDiag::new(error, span(file, attribute.syntax()));

            self.diagnostics.push(diagnostic);
        }

        if let Some(token) = decl.visibility_token() {
            let error = LoweringError::LocalDataVisibility { data: data.clone() };
            let diagnostic = LoweringDiag::new(error, Span::new(file, token.text_trimmed_range()));

            self.diagnostics.push(diagnostic);
        }
    }

    /// The parameters a data type declared inside a body declares, with their kinds.
    ///
    /// A parameter name another parameter of the same declaration is written with is reported:
    /// the two stand for one name in the field types, and the declaration cannot tell them
    /// apart.
    fn local_data_parameters(&mut self, decl: &AdtDecl, data: &Name) -> Vec<TypeParameterData> {
        let parameters = ty::parameters(decl.parameters(), self.file(), &mut self.diagnostics);
        let mut seen: Vec<Name> = Vec::new();

        if let Some(list) = decl.parameters() {
            for parameter in list
                .parameters()
                .iter()
                .filter_map(|parameter| parameter.ok())
            {
                let parameter_name = name(parameter.name());

                if seen.contains(&parameter_name) {
                    let error = LoweringError::DuplicateDataParameter {
                        data: data.clone(),
                        name: parameter_name,
                    };
                    let diagnostic =
                        LoweringDiag::new(error, span(self.file(), parameter.syntax()));

                    self.diagnostics.push(diagnostic);
                } else {
                    seen.push(parameter_name);
                }
            }
        }

        parameters
    }

    /// Reports an item of a `local` the language does not hold inside a body yet.
    fn report_unread_local_item(&mut self, kind: ItemKind, node: &SyntaxNode) {
        let error = LoweringError::LocalItemNotRead { kind };
        let diagnostic = LoweringDiag::new(error, span(self.file(), node));

        self.diagnostics.push(diagnostic);
    }

    /// Lowers an impl declared inside a `local` block ([ADR-0036], [ADR-0037]).
    ///
    /// The impl's parameters and its context are the ones it writes; its members are the
    /// functions that fill its dictionary. Every name is in scope before a member body is
    /// lowered: the name of the impl, the names of its context binders, and the parameters of
    /// the member. A member body reads its own parameters only, as a function declared in a
    /// `local` does.
    ///
    /// An associated type of a local impl is the equation the impl writes; whether the head is
    /// sealed to the body is the check's to say, because only the resolved head shows it.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    fn local_impl(&mut self, decl: &ImplDecl) -> Option<LocalImplId> {
        let file = self.file();
        let implementation = name(decl.name());

        self.local_impl_modifiers(decl, &implementation);

        let parameters = ty::parameters(decl.parameters(), file, &mut self.diagnostics);
        let constraints = decl
            .constraints()
            .map_or_else(ConstraintListData::default, |list| {
                decl::constraints_of(&list, file, &mut self.diagnostics)
            });
        let head = decl.head().ok().map_or(TypeRef::Missing, |head| {
            ty::type_ref(Some(head), file, &mut self.diagnostics)
        });

        let mut associates = Vec::new();
        let mut members = Vec::new();
        let mut bodies = Vec::new();
        let mut seen: Vec<Name> = Vec::new();
        let mut index: u32 = 0;

        if let Ok(ImplBodySyntax::ImplMembers(list)) = decl.body() {
            for node in list.members().syntax().children() {
                let Some(member) = ImplMemberSyntax::cast(node) else {
                    continue;
                };

                match member {
                    ImplMemberSyntax::AssocTypeDecl(assoc) => {
                        let member_name = name(assoc.name());

                        if seen.contains(&member_name) {
                            let error = LoweringError::DuplicateImplMember {
                                implementation: implementation.clone(),
                                name: member_name,
                            };
                            let diagnostic = LoweringDiag::new(error, span(file, assoc.syntax()));

                            self.diagnostics.push(diagnostic);

                            continue;
                        }

                        seen.push(member_name.clone());

                        let parameters =
                            ty::parameters(assoc.parameters(), file, &mut self.diagnostics);
                        let ty = assoc.equation().and_then(|equation| {
                            match equation.ty() {
                                Ok(ty) => Some(ty::type_ref(Some(ty), file, &mut self.diagnostics)),
                                Err(_) => None,
                            }
                        });

                        associates.push(LocalImplAssocData {
                            index,
                            name: member_name,
                            parameters,
                            ty,
                        });
                        index += 1;
                    },
                    ImplMemberSyntax::FunDecl(function) => {
                        let member_name = name(function.name());

                        if seen.contains(&member_name) {
                            let error = LoweringError::DuplicateImplMember {
                                implementation: implementation.clone(),
                                name: member_name,
                            };
                            let diagnostic =
                                LoweringDiag::new(error, span(file, function.syntax()));

                            self.diagnostics.push(diagnostic);

                            continue;
                        }

                        seen.push(member_name.clone());
                        self.local_function_modifiers(&function, &member_name);

                        if function.body().is_none() {
                            let error = LoweringError::ImplMemberWithoutBody {
                                implementation: implementation.clone(),
                                member: member_name.clone(),
                            };
                            let diagnostic =
                                LoweringDiag::new(error, span(file, function.syntax()));

                            self.diagnostics.push(diagnostic);
                        }

                        let parameters =
                            ty::parameters(function.type_parameters(), file, &mut self.diagnostics);
                        let mut signature = decl::signature(&function, file, &mut self.diagnostics);
                        decl::reject_impl_types(
                            &function,
                            &member_name,
                            &mut signature,
                            file,
                            &mut self.diagnostics,
                        );
                        let constraints = function
                            .constraints()
                            .map_or_else(ConstraintListData::default, |list| {
                                decl::constraints_of(&list, file, &mut self.diagnostics)
                            });
                        let mut params = Vec::new();
                        let mut bound = Vec::new();

                        for parameter in decl::parameters(&function) {
                            let (pat, names) =
                                self.pattern(parameter.as_ref().and_then(|it| it.pat().ok()));

                            params.push(pat);
                            bound.extend(
                                names
                                    .into_iter()
                                    .map(|(name, bound)| (name, PathAnchor::Binding(bound))),
                            );
                        }

                        let member_index = index;
                        index += 1;

                        members.push(LocalImplMemberData {
                            index: member_index,
                            name: member_name.clone(),
                            parameters,
                            signature,
                            constraints,
                            params,
                        });
                        bodies.push((member_index, function, member_name, bound));
                    },
                    ImplMemberSyntax::BogusImplMember(_) => {},
                }
            }
        }

        let context: Vec<Name> = constraints
            .binders
            .iter()
            .map(|binder| binder.name.clone())
            .collect();
        let id = self.builder.declare_local_impl(LocalImplData {
            name: implementation.clone(),
            parameters,
            head,
            constraints,
            associates,
            members,
        });

        // The name of the impl is a name of the `local`: a path that writes it is anchored
        // to the impl, so the check can say what a dictionary is when it is used as a value.
        self.names.push((
            implementation.clone(),
            PathAnchor::Local(LocalDefId::Impl(id)),
        ));

        for (index, function, member_name, bound) in bodies {
            let height = self.names.len();
            let outer = self.outer.replace((height, member_name));
            let context_mark = self.local_context.len();

            self.local_context.extend(context.iter().cloned());
            self.names.extend(bound);
            let root = self.optional(function.body().and_then(|body| body.expr().ok()));
            self.names.truncate(height);
            self.local_context.truncate(context_mark);

            self.outer = outer;
            self.builder
                .set_local_member_root(LocalMemberId::new(id, index), root);
        }

        Some(id)
    }

    /// Reports the attributes, the visibility, and `explicit` an impl declared inside a body
    /// carries.
    ///
    /// A local impl has no interface and no module to reach: what the modifiers are about is
    /// an item of a module, and an impl declared in a `local` is not one.
    fn local_impl_modifiers(&mut self, decl: &ImplDecl, implementation: &Name) {
        let file = self.file();
        let mut known = Attributes::default();

        for attribute in decl::attributes(&decl.attributes()) {
            let attribute_name = name(attribute.name());
            let error = if known.insert(&attribute_name) {
                LoweringError::LocalImplAttribute {
                    implementation: implementation.clone(),
                    attribute: attribute_name,
                }
            } else {
                LoweringError::UnknownAttribute {
                    name: attribute_name,
                }
            };
            let diagnostic = LoweringDiag::new(error, span(file, attribute.syntax()));

            self.diagnostics.push(diagnostic);
        }

        if let Some(token) = decl.visibility_token() {
            let error = LoweringError::LocalImplVisibility {
                implementation: implementation.clone(),
            };
            let diagnostic = LoweringDiag::new(error, Span::new(file, token.text_trimmed_range()));

            self.diagnostics.push(diagnostic);
        }

        if let Some(token) = decl.explicit_token() {
            let error = LoweringError::LocalImplExplicit {
                implementation: implementation.clone(),
            };
            let diagnostic = LoweringDiag::new(error, Span::new(file, token.text_trimmed_range()));

            self.diagnostics.push(diagnostic);
        }

        if let Ok(ImplBodySyntax::ImplEntry(entry)) = decl.body() {
            let error = LoweringError::LocalImplAlias {
                implementation: implementation.clone(),
            };
            let diagnostic = LoweringDiag::new(error, span(file, entry.syntax()));

            self.diagnostics.push(diagnostic);
        }
    }

    /// Reports the attributes and the visibility a function declared inside a body carries.
    ///
    /// What an attribute of the language says --- what implements an entity, where a program
    /// begins --- is about an item of a module, and what `pub` reaches is a module as well:
    /// a function declared inside a body carries neither.
    fn local_function_modifiers(&mut self, decl: &FunDecl, function: &Name) {
        let file = self.file();
        let mut known = Attributes::default();

        for attribute in decl::attributes(&decl.attributes()) {
            let attribute_name = name(attribute.name());

            // An attribute the language has is one that belongs to an item of a module; one it
            // has not is a name nothing knows, wherever it is written.
            let error = if known.insert(&attribute_name) {
                LoweringError::LocalFunctionAttribute {
                    function: function.clone(),
                    attribute: attribute_name,
                }
            } else {
                LoweringError::UnknownAttribute {
                    name: attribute_name,
                }
            };

            let diagnostic = LoweringDiag::new(error, span(file, attribute.syntax()));
            self.diagnostics.push(diagnostic);
        }

        if let Some(token) = decl.visibility_token() {
            let error = LoweringError::LocalFunctionVisibility {
                function: function.clone(),
            };
            let diagnostic = LoweringDiag::new(error, Span::new(file, token.text_trimmed_range()));

            self.diagnostics.push(diagnostic);
        }
    }

    /// Lowers a pattern, and reads the names it binds.
    /// Lowers a pattern into the body, and returns the names it binds with the nodes that bind
    /// them.
    ///
    /// A pattern is lowered before the expression it is matched against, and the names it binds
    /// are added to the body only for the expression they are visible in. A constructor pattern
    /// is a path and the patterns of its arguments; the paths of one are anchored the way a path
    /// of an expression is, and a binding is a node of its own, so a name of a destructuring
    /// pattern points at the leaf that binds it.
    fn pattern(&mut self, pat: Option<PatSyntax>) -> (PatId, Vec<(Name, PatId)>) {
        let Some(pat) = pat else {
            return (self.builder.alloc_pat(Pat::Missing), Vec::new());
        };

        let mut names = Vec::new();
        let id = self.pattern_node(&pat, &mut names);

        self.source_map
            .set_pat(id, pat.syntax().text_trimmed_range());

        (id, names)
    }

    /// Lowers one node of a pattern, collecting the bindings it makes.
    fn pattern_node(&mut self, pat: &PatSyntax, names: &mut Vec<(Name, PatId)>) -> PatId {
        let lowered = match pat {
            PatSyntax::WildcardPat(_) => Pat::Wildcard,
            // A pattern the parser could not read binds nothing, which is what a missing
            // pattern means; a reader of the HIR does not have to care how it broke.
            PatSyntax::BogusPat(_) => Pat::Missing,
            PatSyntax::PathPat(path) => {
                let Ok(path) = path.path() else {
                    return self.builder.alloc_pat(Pat::Missing);
                };

                if let Some(name) = pat::binding_name(&path) {
                    let id = self.builder.alloc_pat(Pat::Bind(name.clone()));
                    names.push((name, id));

                    return id;
                }

                Pat::Path(self.pattern_path(&path))
            },
            PatSyntax::ConstructorPat(constructor) => {
                let Some(path) = constructor.path().ok() else {
                    return self.builder.alloc_pat(Pat::Missing);
                };
                let path = self.pattern_path(&path);

                let args = constructor
                    .arguments()
                    .iter()
                    .filter_map(|argument| argument.ok())
                    .map(|argument| {
                        match argument {
                            PatternArgument::NamedPatternArgument(named) => {
                                let name = name(named.name());
                                let pat = match named.pat().ok() {
                                    Some(pat) => self.pattern_node(&pat, names),
                                    None => self.builder.alloc_pat(Pat::Missing),
                                };

                                PatArg::Named { name, pat }
                            },
                            PatternArgument::Pat(pat) => {
                                PatArg::Positional(self.pattern_node(&pat, names))
                            },
                        }
                    })
                    .collect();

                Pat::Constructor { path, args }
            },
            PatSyntax::LiteralPat(literal) => {
                let Some(literal) = literal.literal().ok() else {
                    return self.builder.alloc_pat(Pat::Missing);
                };

                match self.literal_value(&literal) {
                    Some(value) => Pat::Literal(value),
                    None => Pat::Missing,
                }
            },
            // A pattern in parentheses is the pattern it holds.
            PatSyntax::ParenPat(paren) => {
                match paren.pat().ok() {
                    Some(inner) => return self.pattern_node(&inner, names),
                    None => return self.builder.alloc_pat(Pat::Missing),
                }
            },
        };

        self.builder.alloc_pat(lowered)
    }

    /// The path of a pattern, anchored to what the body can tell of it.
    ///
    /// A constructor path is a path of a value, and a path the body cannot anchor is left for
    /// the stage that holds the names of the module: a name that is no binding of the body is
    /// not reported here, because a constructor of a data type is not a module item yet.
    fn pattern_path(&mut self, path: &PathSyntax) -> mlkc_hir_def::PathId {
        let data = self.anchored_path(path);

        self.builder.intern_path(data)
    }

    /// Lowers a literal.
    fn literal(&mut self, literal: &LiteralSyntax) -> ExprId {
        match self.literal_value(literal) {
            Some(value) => self.builder.alloc_expr(Expr::Literal(value)),
            None => self.missing(),
        }
    }

    /// The value a literal is written as.
    fn literal_value(&mut self, literal: &LiteralSyntax) -> Option<Literal> {
        let expr = match literal {
            LiteralSyntax::IntLiteral(int) => {
                let token = int.value_token().ok()?;

                match token.text_trimmed().parse::<i64>() {
                    Ok(value) => Literal::Int(value),
                    // The HIR holds an integer literal as a 64-bit value, and the module
                    // wrote one that does not fit: the value is not there, and the parse says
                    // the literal was.
                    Err(_) => {
                        let error = LoweringError::IntegerLiteralTooLarge {
                            literal: token.text_trimmed().to_owned(),
                        };
                        let diagnostic = LoweringDiag::new(error, span(self.file(), int.syntax()));
                        self.diagnostics.push(diagnostic);

                        return None;
                    },
                }
            },
            LiteralSyntax::StringLiteral(string) => {
                let token = string.value_token().ok()?;
                let value = self.string_value(&token);

                Literal::Str(Interned::new_str(&value))
            },
            LiteralSyntax::BoolLiteral(boolean) => {
                let value = match boolean.value().map(|token| token.kind()) {
                    Ok(SyntaxKind::TRUE_KW) => true,
                    Ok(SyntaxKind::FALSE_KW) => false,
                    // A truth value is built around the word it is written with, so a tree
                    // without one is not a tree the parser makes.
                    _ => return None,
                };

                Literal::Bool(value)
            },
        };

        Some(expr)
    }

    /// What a name in the body denotes: a binding or a function the body declares if it has one,
    /// and otherwise what the module declares.
    ///
    /// The names of the body come first, and the innermost of them: a `let` shadows a parameter
    /// of the same name, and a function declared in a `local` is shadowed by the binding of
    /// a `let` written inside it, which is the order the names are held in. A name that is not
    /// one of the body is read where a value belongs: a path of an expression names a value, and
    /// what the value is is worked out later.
    ///
    /// A name that is a binding below the height of the function declared in a `local` that is
    /// being lowered is a name of the enclosing body: a function declared inside a body is given
    /// its own parameters only, and reading one is what it may not do
    /// ([`BodyLowering::report_outer_binding`]).
    fn anchor(&mut self, path: &PathSyntax, name: &Name) -> PathAnchor {
        let found = self
            .names
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (declared, _))| declared == name)
            .map(|(index, (_, anchor))| (index, anchor.clone()));

        let Some((index, anchor)) = found else {
            return self.tree.scope().anchor(name, Namespace::Value);
        };

        if let Some((height, function)) = self.outer.clone()
            && index < height
            && matches!(anchor, PathAnchor::Binding(_))
            && let Some(written) = path::root_name(path)
        {
            let written = span(self.file(), &written.node);
            self.report_outer_binding(written, &function, Some(name.clone()));
        }

        anchor
    }

    /// Reports a name of the enclosing body read inside a function declared in a `local`.
    ///
    /// A function declared inside a body is given its own parameters only: what the body that
    /// declares it binds --- its parameters, its `let`s, the values a lambda around it carries,
    /// and the value a pipeline of it passes --- is not part of it, and a name that reads one is
    /// a mistake.
    fn report_outer_binding(&mut self, written: Span, function: &Name, name: Option<Name>) {
        let error = LoweringError::LocalFunctionReadsOuterBinding {
            function: function.clone(),
            name,
        };
        let diagnostic = LoweringDiag::new(error, written);

        self.diagnostics.push(diagnostic);
    }

    /// Whether the body declares a name: a binding, or a function of a `local`.
    fn declares(&self, name: &Name) -> bool {
        self.names.iter().any(|(declared, _)| declared == name)
    }

    /// The file the body was read from, which is what a diagnostic points into.
    fn file(&self) -> FileId {
        self.tree.module().0
    }
}

/// The sign a token is, if the language has one.
fn unary_operator(kind: SyntaxKind) -> Option<UnaryOp> {
    let operator = match kind {
        SyntaxKind::MINUS => UnaryOp::Neg,
        SyntaxKind::PLUS => UnaryOp::Pos,
        _ => return None,
    };

    Some(operator)
}

/// The character an escape stands for, if the language has an escape of it.
///
/// The escapes are the ones a string cannot hold as they are: the quote that would close it,
/// the backslash that opens an escape, and the line breaks and the tab that a source is read
/// in rather than written in.
fn escape(character: char) -> Option<char> {
    let escaped = match character {
        '\\' => '\\',
        '"' => '"',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        '0' => '\0',
        _ => return None,
    };

    Some(escaped)
}

/// A byte offset of a file, as the size the tree reads positions in.
///
/// A file is at most `u32::MAX` bytes, which is the size the tree holds it in, so an offset
/// it holds fits here; one that does not is an offset no file has.
fn offset(at: usize) -> TextSize {
    TextSize::try_from(at).unwrap_or(TextSize::from(u32::MAX))
}

/// The operator a token is, if the language has one.
fn operator(kind: SyntaxKind) -> Option<BinaryOp> {
    let operator = match kind {
        SyntaxKind::PLUS => BinaryOp::Add,
        SyntaxKind::MINUS => BinaryOp::Sub,
        SyntaxKind::STAR => BinaryOp::Mul,
        SyntaxKind::SLASH => BinaryOp::Div,
        SyntaxKind::EQ2 => BinaryOp::Eq,
        SyntaxKind::BANG_EQ => BinaryOp::Ne,
        SyntaxKind::LT => BinaryOp::Lt,
        SyntaxKind::LT_EQ => BinaryOp::Le,
        SyntaxKind::GT => BinaryOp::Gt,
        SyntaxKind::GT_EQ => BinaryOp::Ge,
        SyntaxKind::AND2 => BinaryOp::And,
        SyntaxKind::OR2 => BinaryOp::Or,
        _ => return None,
    };

    Some(operator)
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{ItemLocLike, ModuleId, Name, Namespace, PathAnchor, Prelude};
    use mlkc_rowan::AstNode;
    use mlkc_syntax::ModuleRoot;
    use mlkc_vfs::{FileId, RelPathBuf};

    use super::{Expr, FunDecl, Literal};

    /// The path of the file these tests read a module from, which is what the module is called
    /// by: the modules here stand in no project, and a module of none is called by its name.
    fn relative() -> RelPathBuf {
        RelPathBuf::try_from("main.mlk").expect("a relative path")
    }

    /// A declaration that declares no body, and one that declares a body.
    const SOURCE: &str = "\
#[extern]
fun add(left: Int, right: Int): Int

fun main(): Int = 1
";

    /// The declaration of the function `name`, found the way a caller that holds an item tree
    /// and the syntax it was lowered from finds it.
    fn declaration(root: &ModuleRoot, lowered: &crate::LoweredModule, name: &str) -> FunDecl {
        let anchor = lowered
            .item_tree
            .scope()
            .anchor(&Name::new(name), Namespace::Value);
        let PathAnchor::Item(item) = anchor else {
            panic!("the module to declare an entity named `{name}`");
        };
        let position = lowered
            .item_tree
            .syntax_loc(item.item)
            .expect("the entity to have a position");
        let syntax = crate::syntax_at(root, position).expect("the declaration to be there");

        FunDecl::cast(syntax).expect("a function declaration")
    }

    #[test]
    fn a_declaration_that_declares_no_body_has_no_body() {
        let parsed = mlkc_parser::parse(SOURCE);
        let root = parsed.tree::<ModuleRoot>();
        let lowered = crate::lower_module(
            ModuleId(FileId::from_raw(0)),
            &root,
            &Prelude::none(),
            &[],
            relative().as_path(),
        );

        // The work list holds the declaration of a body.
        assert_eq!(lowered.bodies.len(), 1);
        assert_eq!(
            lowered.bodies[0].owner.item().name(),
            Some(&Name::new("main")),
        );

        // The declaration that declares none is an entity of the module all the same, and it
        // has no body to lower: a caller is told what is there rather than handed a body that
        // is not.
        let add = declaration(&root, &lowered, "add");
        assert!(crate::lower_body(&lowered.item_tree, &add, &[]).is_none());
        assert_eq!(lowered.item_tree.scope().len(), 2);

        // The declaration that declares one has it, and it is the body of the expression.
        let main = declaration(&root, &lowered, "main");
        let body = crate::lower_body(&lowered.item_tree, &main, &[]).expect("a body");
        assert!(body.diagnostics.is_empty());
        assert_eq!(body.body[body.body.root()], Expr::Literal(Literal::Int(1)),);
    }

    #[test]
    fn a_name_nothing_denotes_is_reported_where_the_expression_writes_it() {
        let source = "\
fun declared(value: Int): Int =
    value

fun main(): Int =
    let bound = declared(1) in
    bound + nope(2)
";
        let parsed = mlkc_parser::parse(source);
        let root = parsed.tree::<ModuleRoot>();
        let lowered = crate::lower_module(
            ModuleId(FileId::from_raw(0)),
            &root,
            Prelude::standard(),
            &[],
            relative().as_path(),
        );

        let main = declaration(&root, &lowered, "main");
        let body = crate::lower_body(&lowered.item_tree, &main, &[]).expect("a body");

        // What an expression may be rooted at is a binding of the body, a name of the module,
        // and a project the module may name; a name that is none of them is reported where it is
        // written, and the body is the only stage that reads it.
        let messages: Vec<String> = body
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error().message())
            .collect();

        assert_eq!(messages, [
            "the name `nope` is not a name of this module, and names no project",
        ]);
    }

    #[test]
    fn a_name_the_body_knows_is_not_a_name_nothing_denotes() {
        let source = "\
#[builtin]
data Point

fun declared(value: Int): Int =
    value

fun main(): Int =
    let bound = declared(1) in
    bound::get() + declared::get() + Point::make()
";
        let parsed = mlkc_parser::parse(source);
        let root = parsed.tree::<ModuleRoot>();
        let lowered = crate::lower_module(
            ModuleId(FileId::from_raw(0)),
            &root,
            Prelude::standard(),
            &[],
            relative().as_path(),
        );

        let main = declaration(&root, &lowered, "main");
        let body = crate::lower_body(&lowered.item_tree, &main, &[]).expect("a body");

        // A binding the body made, a name of the module written where a path root is not read,
        // and a name of another namespace are names the body knows: what the names after one of
        // them denote is the language's business, and not a name that is not there.
        assert!(body.diagnostics.is_empty(), "{:?}", body.diagnostics);
    }

    #[test]
    fn a_type_a_body_writes_is_anchored_and_a_name_it_cannot_name_is_reported() {
        let source = "\
#[builtin]
data Point

#[extern]
fun declared(value: Point): Point

fun main(): Point =
    declared[Point](1) + declared[Missing](1)
";
        let parsed = mlkc_parser::parse(source);
        let root = parsed.tree::<ModuleRoot>();
        let lowered = crate::lower_module(
            ModuleId(FileId::from_raw(0)),
            &root,
            Prelude::standard(),
            &[],
            relative().as_path(),
        );

        let main = declaration(&root, &lowered, "main");
        let body = crate::lower_body(&lowered.item_tree, &main, &[]).expect("a body");

        // A type written in a body is a type like any other: a name of the module is what its
        // root is read as, and a name the module knows nothing of is reported where it is
        // written, as the name of an expression is.
        let dumped = mlkc_hir_def::dump::body(&lowered.bodies[0].owner, &body.body);

        assert!(dumped.contains("declared[Point -> data Point]"), "{dumped}");
        assert!(
            dumped.contains("declared[Missing -> unresolved]"),
            "{dumped}"
        );

        let messages: Vec<String> = body
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error().message())
            .collect();

        assert_eq!(messages, [
            "the name `Missing` is not a name of this module, and names no project",
        ]);
    }
}
