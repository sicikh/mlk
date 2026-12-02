//! Generated file, do not edit by hand, see `xtask/codegen`

#![allow(clippy::redundant_closure)]
use mlkc_rowan::AstNode;
#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the generated factories name every node type and token of the grammar"
    )
)]
use mlkc_syntax::{SyntaxElement, SyntaxNode, SyntaxToken, *};
pub(crate) fn adt_constructors(
    eq_token: SyntaxToken,
    constructors: ConstructorList,
) -> AdtConstructorsBuilder {
    AdtConstructorsBuilder {
        eq_token,
        constructors,
        bitwise_or_token: None,
    }
}
pub(crate) struct AdtConstructorsBuilder {
    eq_token: SyntaxToken,
    constructors: ConstructorList,
    bitwise_or_token: Option<SyntaxToken>,
}
impl AdtConstructorsBuilder {
    pub(crate) fn with_bitwise_or_token(mut self, bitwise_or_token: SyntaxToken) -> Self {
        self.bitwise_or_token = Some(bitwise_or_token);
        self
    }
    pub(crate) fn build(self) -> AdtConstructors {
        AdtConstructors::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ADT_CONSTRUCTORS, [
            Some(SyntaxElement::Token(self.eq_token)),
            self.bitwise_or_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Node(self.constructors.into_syntax())),
        ]))
    }
}
pub(crate) fn adt_decl(
    attributes: AttributeList,
    data_token: SyntaxToken,
    name: Name,
) -> AdtDeclBuilder {
    AdtDeclBuilder {
        attributes,
        data_token,
        name,
        visibility_token: None,
        parameters: None,
        fields: None,
        constructors: None,
    }
}
pub(crate) struct AdtDeclBuilder {
    attributes: AttributeList,
    data_token: SyntaxToken,
    name: Name,
    visibility_token: Option<SyntaxToken>,
    parameters: Option<TypeParameters>,
    fields: Option<AdtFields>,
    constructors: Option<AdtConstructors>,
}
impl AdtDeclBuilder {
    pub(crate) fn with_visibility_token(mut self, visibility_token: SyntaxToken) -> Self {
        self.visibility_token = Some(visibility_token);
        self
    }
    pub(crate) fn with_parameters(mut self, parameters: TypeParameters) -> Self {
        self.parameters = Some(parameters);
        self
    }
    pub(crate) fn with_fields(mut self, fields: AdtFields) -> Self {
        self.fields = Some(fields);
        self
    }
    pub(crate) fn with_constructors(mut self, constructors: AdtConstructors) -> Self {
        self.constructors = Some(constructors);
        self
    }
    pub(crate) fn build(self) -> AdtDecl {
        AdtDecl::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ADT_DECL, [
            Some(SyntaxElement::Node(self.attributes.into_syntax())),
            self.visibility_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Token(self.data_token)),
            Some(SyntaxElement::Node(self.name.into_syntax())),
            self.parameters
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            self.fields
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            self.constructors
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn adt_fields(
    l_paren_token: SyntaxToken,
    fields: AdtFieldList,
    r_paren_token: SyntaxToken,
) -> AdtFields {
    AdtFields::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ADT_FIELDS, [
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(fields.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn arrow_parameter(ty: Type) -> ArrowParameter {
    ArrowParameter::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ARROW_PARAMETER, [
        Some(SyntaxElement::Node(ty.into_syntax())),
    ]))
}
pub(crate) fn arrow_type(
    parameters: ArrowParameterList,
    arrow_token: SyntaxToken,
    result: Type,
) -> ArrowType {
    ArrowType::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ARROW_TYPE, [
        Some(SyntaxElement::Node(parameters.into_syntax())),
        Some(SyntaxElement::Token(arrow_token)),
        Some(SyntaxElement::Node(result.into_syntax())),
    ]))
}
pub(crate) fn attribute(
    hash_token: SyntaxToken,
    l_brack_token: SyntaxToken,
    name: Name,
    r_brack_token: SyntaxToken,
) -> Attribute {
    Attribute::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ATTRIBUTE, [
        Some(SyntaxElement::Token(hash_token)),
        Some(SyntaxElement::Token(l_brack_token)),
        Some(SyntaxElement::Node(name.into_syntax())),
        Some(SyntaxElement::Token(r_brack_token)),
    ]))
}
pub(crate) fn bin_expr(lhs: Expr, operator_token_token: SyntaxToken, rhs: Expr) -> BinExpr {
    BinExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BIN_EXPR, [
        Some(SyntaxElement::Node(lhs.into_syntax())),
        Some(SyntaxElement::Token(operator_token_token)),
        Some(SyntaxElement::Node(rhs.into_syntax())),
    ]))
}
pub(crate) fn bool_literal(value_token: SyntaxToken) -> BoolLiteral {
    BoolLiteral::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOOL_LITERAL, [Some(
        SyntaxElement::Token(value_token),
    )]))
}
pub(crate) fn call_expr(
    function: Expr,
    l_paren_token: SyntaxToken,
    arguments: ArgumentList,
    r_paren_token: SyntaxToken,
) -> CallExpr {
    CallExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::CALL_EXPR, [
        Some(SyntaxElement::Node(function.into_syntax())),
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(arguments.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn constructor(name: Name) -> ConstructorBuilder {
    ConstructorBuilder {
        name,
        visibility_token: None,
        fields: None,
    }
}
pub(crate) struct ConstructorBuilder {
    name: Name,
    visibility_token: Option<SyntaxToken>,
    fields: Option<AdtFields>,
}
impl ConstructorBuilder {
    pub(crate) fn with_visibility_token(mut self, visibility_token: SyntaxToken) -> Self {
        self.visibility_token = Some(visibility_token);
        self
    }
    pub(crate) fn with_fields(mut self, fields: AdtFields) -> Self {
        self.fields = Some(fields);
        self
    }
    pub(crate) fn build(self) -> Constructor {
        Constructor::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::CONSTRUCTOR, [
            self.visibility_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Node(self.name.into_syntax())),
            self.fields
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn constructor_pat(
    path: Path,
    l_paren_token: SyntaxToken,
    arguments: PatternArgumentList,
    r_paren_token: SyntaxToken,
) -> ConstructorPat {
    ConstructorPat::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::CONSTRUCTOR_PAT, [
        Some(SyntaxElement::Node(path.into_syntax())),
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(arguments.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn else_branch(else_token: SyntaxToken, expr: Expr) -> ElseBranch {
    ElseBranch::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::ELSE_BRANCH, [
        Some(SyntaxElement::Token(else_token)),
        Some(SyntaxElement::Node(expr.into_syntax())),
    ]))
}
pub(crate) fn field_expr(receiver: Expr, dot_token: SyntaxToken, field: Name) -> FieldExpr {
    FieldExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::FIELD_EXPR, [
        Some(SyntaxElement::Node(receiver.into_syntax())),
        Some(SyntaxElement::Token(dot_token)),
        Some(SyntaxElement::Node(field.into_syntax())),
    ]))
}
pub(crate) fn fun_body(eq_token: SyntaxToken, expr: Expr) -> FunBody {
    FunBody::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::FUN_BODY, [
        Some(SyntaxElement::Token(eq_token)),
        Some(SyntaxElement::Node(expr.into_syntax())),
    ]))
}
pub(crate) fn fun_decl(
    attributes: AttributeList,
    fun_token: SyntaxToken,
    name: Name,
    parameters: Parameters,
) -> FunDeclBuilder {
    FunDeclBuilder {
        attributes,
        fun_token,
        name,
        parameters,
        visibility_token: None,
        return_type_annotation: None,
        body: None,
    }
}
pub(crate) struct FunDeclBuilder {
    attributes: AttributeList,
    fun_token: SyntaxToken,
    name: Name,
    parameters: Parameters,
    visibility_token: Option<SyntaxToken>,
    return_type_annotation: Option<FunReturnTypeAnnotation>,
    body: Option<FunBody>,
}
impl FunDeclBuilder {
    pub(crate) fn with_visibility_token(mut self, visibility_token: SyntaxToken) -> Self {
        self.visibility_token = Some(visibility_token);
        self
    }
    pub(crate) fn with_return_type_annotation(
        mut self,
        return_type_annotation: FunReturnTypeAnnotation,
    ) -> Self {
        self.return_type_annotation = Some(return_type_annotation);
        self
    }
    pub(crate) fn with_body(mut self, body: FunBody) -> Self {
        self.body = Some(body);
        self
    }
    pub(crate) fn build(self) -> FunDecl {
        FunDecl::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::FUN_DECL, [
            Some(SyntaxElement::Node(self.attributes.into_syntax())),
            self.visibility_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Token(self.fun_token)),
            Some(SyntaxElement::Node(self.name.into_syntax())),
            Some(SyntaxElement::Node(self.parameters.into_syntax())),
            self.return_type_annotation
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            self.body
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn fun_return_type_annotation(
    colon_token: SyntaxToken,
    return_type: Type,
) -> FunReturnTypeAnnotation {
    FunReturnTypeAnnotation::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::FUN_RETURN_TYPE_ANNOTATION,
        [
            Some(SyntaxElement::Token(colon_token)),
            Some(SyntaxElement::Node(return_type.into_syntax())),
        ],
    ))
}
pub(crate) fn if_arm(
    elif_token: SyntaxToken,
    condition: Expr,
    then_token: SyntaxToken,
    body: Expr,
) -> IfArm {
    IfArm::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::IF_ARM, [
        Some(SyntaxElement::Token(elif_token)),
        Some(SyntaxElement::Node(condition.into_syntax())),
        Some(SyntaxElement::Token(then_token)),
        Some(SyntaxElement::Node(body.into_syntax())),
    ]))
}
pub(crate) fn if_expr(
    if_token: SyntaxToken,
    condition: Expr,
    then_token: SyntaxToken,
    then_branch: Expr,
    arms: IfArmList,
) -> IfExprBuilder {
    IfExprBuilder {
        if_token,
        condition,
        then_token,
        then_branch,
        arms,
        else_branch: None,
    }
}
pub(crate) struct IfExprBuilder {
    if_token: SyntaxToken,
    condition: Expr,
    then_token: SyntaxToken,
    then_branch: Expr,
    arms: IfArmList,
    else_branch: Option<ElseBranch>,
}
impl IfExprBuilder {
    pub(crate) fn with_else_branch(mut self, else_branch: ElseBranch) -> Self {
        self.else_branch = Some(else_branch);
        self
    }
    pub(crate) fn build(self) -> IfExpr {
        IfExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::IF_EXPR, [
            Some(SyntaxElement::Token(self.if_token)),
            Some(SyntaxElement::Node(self.condition.into_syntax())),
            Some(SyntaxElement::Token(self.then_token)),
            Some(SyntaxElement::Node(self.then_branch.into_syntax())),
            Some(SyntaxElement::Node(self.arms.into_syntax())),
            self.else_branch
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn infer_type(underscore_token: SyntaxToken) -> InferType {
    InferType::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::INFER_TYPE, [Some(
        SyntaxElement::Token(underscore_token),
    )]))
}
pub(crate) fn int_literal(value_token: SyntaxToken) -> IntLiteral {
    IntLiteral::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::INT_LITERAL, [Some(
        SyntaxElement::Token(value_token),
    )]))
}
pub(crate) fn lambda_expr(
    fn_token: SyntaxToken,
    l_paren_token: SyntaxToken,
    parameters: LambdaParameterList,
    r_paren_token: SyntaxToken,
    fat_arrow_token: SyntaxToken,
    body: Expr,
) -> LambdaExpr {
    LambdaExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::LAMBDA_EXPR, [
        Some(SyntaxElement::Token(fn_token)),
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(parameters.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
        Some(SyntaxElement::Token(fat_arrow_token)),
        Some(SyntaxElement::Node(body.into_syntax())),
    ]))
}
pub(crate) fn let_expr(
    let_token: SyntaxToken,
    pat: Pat,
    eq_token: SyntaxToken,
    expr: Expr,
    in_token: SyntaxToken,
    body: Expr,
) -> LetExpr {
    LetExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::LET_EXPR, [
        Some(SyntaxElement::Token(let_token)),
        Some(SyntaxElement::Node(pat.into_syntax())),
        Some(SyntaxElement::Token(eq_token)),
        Some(SyntaxElement::Node(expr.into_syntax())),
        Some(SyntaxElement::Token(in_token)),
        Some(SyntaxElement::Node(body.into_syntax())),
    ]))
}
pub(crate) fn literal_pat(literal: Literal) -> LiteralPat {
    LiteralPat::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::LITERAL_PAT, [Some(
        SyntaxElement::Node(literal.into_syntax()),
    )]))
}
pub(crate) fn local_expr(
    local_token: SyntaxToken,
    items: ModuleItemList,
    in_token: SyntaxToken,
    body: Expr,
) -> LocalExpr {
    LocalExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::LOCAL_EXPR, [
        Some(SyntaxElement::Token(local_token)),
        Some(SyntaxElement::Node(items.into_syntax())),
        Some(SyntaxElement::Token(in_token)),
        Some(SyntaxElement::Node(body.into_syntax())),
    ]))
}
pub(crate) fn match_arm(pat: Pat, fat_arrow_token: SyntaxToken, body: Expr) -> MatchArmBuilder {
    MatchArmBuilder {
        pat,
        fat_arrow_token,
        body,
        bitwise_or_token: None,
    }
}
pub(crate) struct MatchArmBuilder {
    pat: Pat,
    fat_arrow_token: SyntaxToken,
    body: Expr,
    bitwise_or_token: Option<SyntaxToken>,
}
impl MatchArmBuilder {
    pub(crate) fn with_bitwise_or_token(mut self, bitwise_or_token: SyntaxToken) -> Self {
        self.bitwise_or_token = Some(bitwise_or_token);
        self
    }
    pub(crate) fn build(self) -> MatchArm {
        MatchArm::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::MATCH_ARM, [
            self.bitwise_or_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Node(self.pat.into_syntax())),
            Some(SyntaxElement::Token(self.fat_arrow_token)),
            Some(SyntaxElement::Node(self.body.into_syntax())),
        ]))
    }
}
pub(crate) fn match_expr(
    match_token: SyntaxToken,
    scrutinee: Expr,
    with_token: SyntaxToken,
    arms: MatchArmList,
    end_token: SyntaxToken,
) -> MatchExpr {
    MatchExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::MATCH_EXPR, [
        Some(SyntaxElement::Token(match_token)),
        Some(SyntaxElement::Node(scrutinee.into_syntax())),
        Some(SyntaxElement::Token(with_token)),
        Some(SyntaxElement::Node(arms.into_syntax())),
        Some(SyntaxElement::Token(end_token)),
    ]))
}
pub(crate) fn module_preamble(
    attributes: AttributeList,
    module_token: SyntaxToken,
    name: Path,
) -> ModulePreamble {
    ModulePreamble::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::MODULE_PREAMBLE, [
        Some(SyntaxElement::Node(attributes.into_syntax())),
        Some(SyntaxElement::Token(module_token)),
        Some(SyntaxElement::Node(name.into_syntax())),
    ]))
}
pub(crate) fn module_root(items: ModuleItemList, eof_token: SyntaxToken) -> ModuleRootBuilder {
    ModuleRootBuilder {
        items,
        eof_token,
        bom_token: None,
        preamble: None,
    }
}
pub(crate) struct ModuleRootBuilder {
    items: ModuleItemList,
    eof_token: SyntaxToken,
    bom_token: Option<SyntaxToken>,
    preamble: Option<ModulePreamble>,
}
impl ModuleRootBuilder {
    pub(crate) fn with_bom_token(mut self, bom_token: SyntaxToken) -> Self {
        self.bom_token = Some(bom_token);
        self
    }
    pub(crate) fn with_preamble(mut self, preamble: ModulePreamble) -> Self {
        self.preamble = Some(preamble);
        self
    }
    pub(crate) fn build(self) -> ModuleRoot {
        ModuleRoot::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::MODULE_ROOT, [
            self.bom_token.map(|token| SyntaxElement::Token(token)),
            self.preamble
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            Some(SyntaxElement::Node(self.items.into_syntax())),
            Some(SyntaxElement::Token(self.eof_token)),
        ]))
    }
}
pub(crate) fn name(value_token: SyntaxToken) -> Name {
    Name::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::NAME, [Some(
        SyntaxElement::Token(value_token),
    )]))
}
pub(crate) fn named_field(name: Name, colon_token: SyntaxToken, ty: Type) -> NamedField {
    NamedField::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::NAMED_FIELD, [
        Some(SyntaxElement::Node(name.into_syntax())),
        Some(SyntaxElement::Token(colon_token)),
        Some(SyntaxElement::Node(ty.into_syntax())),
    ]))
}
pub(crate) fn named_pattern_argument(
    name: Name,
    eq_token: SyntaxToken,
    pat: Pat,
) -> NamedPatternArgument {
    NamedPatternArgument::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::NAMED_PATTERN_ARGUMENT,
        [
            Some(SyntaxElement::Node(name.into_syntax())),
            Some(SyntaxElement::Token(eq_token)),
            Some(SyntaxElement::Node(pat.into_syntax())),
        ],
    ))
}
pub(crate) fn parameter(pat: Pat) -> ParameterBuilder {
    ParameterBuilder {
        pat,
        type_annotation: None,
    }
}
pub(crate) struct ParameterBuilder {
    pat: Pat,
    type_annotation: Option<TypeAnnotation>,
}
impl ParameterBuilder {
    pub(crate) fn with_type_annotation(mut self, type_annotation: TypeAnnotation) -> Self {
        self.type_annotation = Some(type_annotation);
        self
    }
    pub(crate) fn build(self) -> Parameter {
        Parameter::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PARAMETER, [
            Some(SyntaxElement::Node(self.pat.into_syntax())),
            self.type_annotation
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn parameters(
    l_paren_token: SyntaxToken,
    items: ParameterList,
    r_paren_token: SyntaxToken,
) -> Parameters {
    Parameters::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PARAMETERS, [
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(items.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn paren_expr(
    l_paren_token: SyntaxToken,
    expr: Expr,
    r_paren_token: SyntaxToken,
) -> ParenExpr {
    ParenExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PAREN_EXPR, [
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(expr.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn paren_pat(
    l_paren_token: SyntaxToken,
    pat: Pat,
    r_paren_token: SyntaxToken,
) -> ParenPat {
    ParenPat::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PAREN_PAT, [
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(pat.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn paren_type(
    l_paren_token: SyntaxToken,
    items: TypeList,
    r_paren_token: SyntaxToken,
) -> ParenType {
    ParenType::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PAREN_TYPE, [
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(items.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn path(segment: PathSegment) -> PathBuilder {
    PathBuilder {
        segment,
        qualifier: None,
    }
}
pub(crate) struct PathBuilder {
    segment: PathSegment,
    qualifier: Option<PathQualifier>,
}
impl PathBuilder {
    pub(crate) fn with_qualifier(mut self, qualifier: PathQualifier) -> Self {
        self.qualifier = Some(qualifier);
        self
    }
    pub(crate) fn build(self) -> Path {
        Path::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PATH, [
            self.qualifier
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            Some(SyntaxElement::Node(self.segment.into_syntax())),
        ]))
    }
}
pub(crate) fn path_expr(path: Path) -> PathExpr {
    PathExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PATH_EXPR, [Some(
        SyntaxElement::Node(path.into_syntax()),
    )]))
}
pub(crate) fn path_pat(path: Path) -> PathPat {
    PathPat::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PATH_PAT, [Some(
        SyntaxElement::Node(path.into_syntax()),
    )]))
}
pub(crate) fn path_qualifier(path: Path, double_colon_token: SyntaxToken) -> PathQualifier {
    PathQualifier::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PATH_QUALIFIER, [
        Some(SyntaxElement::Node(path.into_syntax())),
        Some(SyntaxElement::Token(double_colon_token)),
    ]))
}
pub(crate) fn path_segment(root: PathRoot) -> PathSegmentBuilder {
    PathSegmentBuilder {
        root,
        type_args: None,
    }
}
pub(crate) struct PathSegmentBuilder {
    root: PathRoot,
    type_args: Option<TypeArgs>,
}
impl PathSegmentBuilder {
    pub(crate) fn with_type_args(mut self, type_args: TypeArgs) -> Self {
        self.type_args = Some(type_args);
        self
    }
    pub(crate) fn build(self) -> PathSegment {
        PathSegment::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PATH_SEGMENT, [
            Some(SyntaxElement::Node(self.root.into_syntax())),
            self.type_args
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn path_type(path: Path) -> PathType {
    PathType::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PATH_TYPE, [Some(
        SyntaxElement::Node(path.into_syntax()),
    )]))
}
pub(crate) fn pipe_expr(lhs: Expr, pipe_token: SyntaxToken, step: Expr) -> PipeExpr {
    PipeExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PIPE_EXPR, [
        Some(SyntaxElement::Node(lhs.into_syntax())),
        Some(SyntaxElement::Token(pipe_token)),
        Some(SyntaxElement::Node(step.into_syntax())),
    ]))
}
pub(crate) fn placeholder_expr(underscore_token: SyntaxToken) -> PlaceholderExpr {
    PlaceholderExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PLACEHOLDER_EXPR, [
        Some(SyntaxElement::Token(underscore_token)),
    ]))
}
pub(crate) fn positional_field(ty: Type) -> PositionalField {
    PositionalField::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::POSITIONAL_FIELD, [
        Some(SyntaxElement::Node(ty.into_syntax())),
    ]))
}
pub(crate) fn project(project_token: SyntaxToken) -> Project {
    Project::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::PROJECT, [Some(
        SyntaxElement::Token(project_token),
    )]))
}
pub(crate) fn string_literal(value_token: SyntaxToken) -> StringLiteral {
    StringLiteral::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::STRING_LITERAL, [
        Some(SyntaxElement::Token(value_token)),
    ]))
}
pub(crate) fn tuple_type(
    l_paren_token: SyntaxToken,
    items: TypeList,
    r_paren_token: SyntaxToken,
) -> TupleType {
    TupleType::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TUPLE_TYPE, [
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(items.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn type_alias_decl(
    attributes: AttributeList,
    type_token: SyntaxToken,
    name: Name,
    eq_token: SyntaxToken,
    ty: Type,
) -> TypeAliasDeclBuilder {
    TypeAliasDeclBuilder {
        attributes,
        type_token,
        name,
        eq_token,
        ty,
        visibility_token: None,
        parameters: None,
    }
}
pub(crate) struct TypeAliasDeclBuilder {
    attributes: AttributeList,
    type_token: SyntaxToken,
    name: Name,
    eq_token: SyntaxToken,
    ty: Type,
    visibility_token: Option<SyntaxToken>,
    parameters: Option<TypeParameters>,
}
impl TypeAliasDeclBuilder {
    pub(crate) fn with_visibility_token(mut self, visibility_token: SyntaxToken) -> Self {
        self.visibility_token = Some(visibility_token);
        self
    }
    pub(crate) fn with_parameters(mut self, parameters: TypeParameters) -> Self {
        self.parameters = Some(parameters);
        self
    }
    pub(crate) fn build(self) -> TypeAliasDecl {
        TypeAliasDecl::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_ALIAS_DECL, [
            Some(SyntaxElement::Node(self.attributes.into_syntax())),
            self.visibility_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Token(self.type_token)),
            Some(SyntaxElement::Node(self.name.into_syntax())),
            self.parameters
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            Some(SyntaxElement::Token(self.eq_token)),
            Some(SyntaxElement::Node(self.ty.into_syntax())),
        ]))
    }
}
pub(crate) fn type_annotation(colon_token: SyntaxToken, ty: Type) -> TypeAnnotation {
    TypeAnnotation::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_ANNOTATION, [
        Some(SyntaxElement::Token(colon_token)),
        Some(SyntaxElement::Node(ty.into_syntax())),
    ]))
}
pub(crate) fn type_args(
    l_brack_token: SyntaxToken,
    type_arg_list: TypeArgList,
    r_brack_token: SyntaxToken,
) -> TypeArgs {
    TypeArgs::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_ARGS, [
        Some(SyntaxElement::Token(l_brack_token)),
        Some(SyntaxElement::Node(type_arg_list.into_syntax())),
        Some(SyntaxElement::Token(r_brack_token)),
    ]))
}
pub(crate) fn type_lambda(
    fn_token: SyntaxToken,
    parameters: TypeParameters,
    fat_arrow_token: SyntaxToken,
    body: Type,
) -> TypeLambda {
    TypeLambda::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_LAMBDA, [
        Some(SyntaxElement::Token(fn_token)),
        Some(SyntaxElement::Node(parameters.into_syntax())),
        Some(SyntaxElement::Token(fat_arrow_token)),
        Some(SyntaxElement::Node(body.into_syntax())),
    ]))
}
pub(crate) fn type_parameter(name: Name) -> TypeParameterBuilder {
    TypeParameterBuilder { name, kind: None }
}
pub(crate) struct TypeParameterBuilder {
    name: Name,
    kind: Option<TypeParameterKind>,
}
impl TypeParameterBuilder {
    pub(crate) fn with_kind(mut self, kind: TypeParameterKind) -> Self {
        self.kind = Some(kind);
        self
    }
    pub(crate) fn build(self) -> TypeParameter {
        TypeParameter::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_PARAMETER, [
            Some(SyntaxElement::Node(self.name.into_syntax())),
            self.kind
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn type_parameter_kind(colon_token: SyntaxToken, kind: Type) -> TypeParameterKind {
    TypeParameterKind::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_PARAMETER_KIND, [
        Some(SyntaxElement::Token(colon_token)),
        Some(SyntaxElement::Node(kind.into_syntax())),
    ]))
}
pub(crate) fn type_parameters(
    l_brack_token: SyntaxToken,
    parameters: TypeParameterList,
    r_brack_token: SyntaxToken,
) -> TypeParameters {
    TypeParameters::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::TYPE_PARAMETERS, [
        Some(SyntaxElement::Token(l_brack_token)),
        Some(SyntaxElement::Node(parameters.into_syntax())),
        Some(SyntaxElement::Token(r_brack_token)),
    ]))
}
pub(crate) fn ufcs_call(
    receiver: Expr,
    arrow_token: SyntaxToken,
    callee: Path,
    l_paren_token: SyntaxToken,
    arguments: ArgumentList,
    r_paren_token: SyntaxToken,
) -> UfcsCall {
    UfcsCall::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::UFCS_CALL, [
        Some(SyntaxElement::Node(receiver.into_syntax())),
        Some(SyntaxElement::Token(arrow_token)),
        Some(SyntaxElement::Node(callee.into_syntax())),
        Some(SyntaxElement::Token(l_paren_token)),
        Some(SyntaxElement::Node(arguments.into_syntax())),
        Some(SyntaxElement::Token(r_paren_token)),
    ]))
}
pub(crate) fn unary_expr(operator_token_token: SyntaxToken, operand: Expr) -> UnaryExpr {
    UnaryExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::UNARY_EXPR, [
        Some(SyntaxElement::Token(operator_token_token)),
        Some(SyntaxElement::Node(operand.into_syntax())),
    ]))
}
pub(crate) fn use_alias(as_token: SyntaxToken, name: Name) -> UseAlias {
    UseAlias::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::USE_ALIAS, [
        Some(SyntaxElement::Token(as_token)),
        Some(SyntaxElement::Node(name.into_syntax())),
    ]))
}
pub(crate) fn use_decl(use_token: SyntaxToken, tree: UseTree) -> UseDeclBuilder {
    UseDeclBuilder {
        use_token,
        tree,
        visibility_token: None,
    }
}
pub(crate) struct UseDeclBuilder {
    use_token: SyntaxToken,
    tree: UseTree,
    visibility_token: Option<SyntaxToken>,
}
impl UseDeclBuilder {
    pub(crate) fn with_visibility_token(mut self, visibility_token: SyntaxToken) -> Self {
        self.visibility_token = Some(visibility_token);
        self
    }
    pub(crate) fn build(self) -> UseDecl {
        UseDecl::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::USE_DECL, [
            self.visibility_token
                .map(|token| SyntaxElement::Token(token)),
            Some(SyntaxElement::Token(self.use_token)),
            Some(SyntaxElement::Node(self.tree.into_syntax())),
        ]))
    }
}
pub(crate) fn use_group(
    double_colon_token: SyntaxToken,
    l_curly_token: SyntaxToken,
    items: UseGroupItemList,
    r_curly_token: SyntaxToken,
) -> UseGroup {
    UseGroup::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::USE_GROUP, [
        Some(SyntaxElement::Token(double_colon_token)),
        Some(SyntaxElement::Token(l_curly_token)),
        Some(SyntaxElement::Node(items.into_syntax())),
        Some(SyntaxElement::Token(r_curly_token)),
    ]))
}
pub(crate) fn use_self(self_token: SyntaxToken) -> UseSelfBuilder {
    UseSelfBuilder {
        self_token,
        alias: None,
    }
}
pub(crate) struct UseSelfBuilder {
    self_token: SyntaxToken,
    alias: Option<UseAlias>,
}
impl UseSelfBuilder {
    pub(crate) fn with_alias(mut self, alias: UseAlias) -> Self {
        self.alias = Some(alias);
        self
    }
    pub(crate) fn build(self) -> UseSelf {
        UseSelf::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::USE_SELF, [
            Some(SyntaxElement::Token(self.self_token)),
            self.alias
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn use_tree(path: Path) -> UseTreeBuilder {
    UseTreeBuilder {
        path,
        group: None,
        alias: None,
    }
}
pub(crate) struct UseTreeBuilder {
    path: Path,
    group: Option<UseGroup>,
    alias: Option<UseAlias>,
}
impl UseTreeBuilder {
    pub(crate) fn with_group(mut self, group: UseGroup) -> Self {
        self.group = Some(group);
        self
    }
    pub(crate) fn with_alias(mut self, alias: UseAlias) -> Self {
        self.alias = Some(alias);
        self
    }
    pub(crate) fn build(self) -> UseTree {
        UseTree::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::USE_TREE, [
            Some(SyntaxElement::Node(self.path.into_syntax())),
            self.group
                .map(|token| SyntaxElement::Node(token.into_syntax())),
            self.alias
                .map(|token| SyntaxElement::Node(token.into_syntax())),
        ]))
    }
}
pub(crate) fn wildcard_pat(underscore_token: SyntaxToken) -> WildcardPat {
    WildcardPat::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::WILDCARD_PAT, [Some(
        SyntaxElement::Token(underscore_token),
    )]))
}
pub(crate) fn adt_field_list<I, S>(items: I, separators: S) -> AdtFieldList
where
    I: IntoIterator<Item = AdtField>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    AdtFieldList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::ADT_FIELD_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn argument_list<I, S>(items: I, separators: S) -> ArgumentList
where
    I: IntoIterator<Item = Expr>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    ArgumentList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::ARGUMENT_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn attribute_list<I>(items: I) -> AttributeList
where
    I: IntoIterator<Item = Attribute>,
    I::IntoIter: ExactSizeIterator,
{
    AttributeList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::ATTRIBUTE_LIST,
        items
            .into_iter()
            .map(|item| Some(item.into_syntax().into())),
    ))
}
pub(crate) fn constructor_list<I, S>(items: I, separators: S) -> ConstructorList
where
    I: IntoIterator<Item = Constructor>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    ConstructorList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::CONSTRUCTOR_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn if_arm_list<I>(items: I) -> IfArmList
where
    I: IntoIterator<Item = IfArm>,
    I::IntoIter: ExactSizeIterator,
{
    IfArmList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::IF_ARM_LIST,
        items
            .into_iter()
            .map(|item| Some(item.into_syntax().into())),
    ))
}
pub(crate) fn lambda_parameter_list<I, S>(items: I, separators: S) -> LambdaParameterList
where
    I: IntoIterator<Item = AnyParameter>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    LambdaParameterList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::LAMBDA_PARAMETER_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn match_arm_list<I>(items: I) -> MatchArmList
where
    I: IntoIterator<Item = MatchArm>,
    I::IntoIter: ExactSizeIterator,
{
    MatchArmList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::MATCH_ARM_LIST,
        items
            .into_iter()
            .map(|item| Some(item.into_syntax().into())),
    ))
}
pub(crate) fn module_item_list<I>(items: I) -> ModuleItemList
where
    I: IntoIterator<Item = ModuleItem>,
    I::IntoIter: ExactSizeIterator,
{
    ModuleItemList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::MODULE_ITEM_LIST,
        items
            .into_iter()
            .map(|item| Some(item.into_syntax().into())),
    ))
}
pub(crate) fn parameter_list<I, S>(items: I, separators: S) -> ParameterList
where
    I: IntoIterator<Item = AnyParameter>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    ParameterList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::PARAMETER_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn pattern_argument_list<I, S>(items: I, separators: S) -> PatternArgumentList
where
    I: IntoIterator<Item = PatternArgument>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    PatternArgumentList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::PATTERN_ARGUMENT_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn type_arg_list<I, S>(items: I, separators: S) -> TypeArgList
where
    I: IntoIterator<Item = Type>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    TypeArgList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::TYPE_ARG_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn type_list<I, S>(items: I, separators: S) -> TypeList
where
    I: IntoIterator<Item = Type>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    TypeList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::TYPE_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn type_parameter_list<I, S>(items: I, separators: S) -> TypeParameterList
where
    I: IntoIterator<Item = TypeParameter>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    TypeParameterList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::TYPE_PARAMETER_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn use_group_item_list<I, S>(items: I, separators: S) -> UseGroupItemList
where
    I: IntoIterator<Item = UseGroupItem>,
    I::IntoIter: ExactSizeIterator,
    S: IntoIterator<Item = SyntaxToken>,
    S::IntoIter: ExactSizeIterator,
{
    let mut items = items.into_iter();
    let mut separators = separators.into_iter();
    let length = items.len() + separators.len();
    UseGroupItemList::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::USE_GROUP_ITEM_LIST,
        (0..length).map(|index| {
            if index % 2 == 0 {
                Some(items.next()?.into_syntax().into())
            } else {
                Some(separators.next()?.into())
            }
        }),
    ))
}
pub(crate) fn bogus<I>(slots: I) -> Bogus
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    Bogus::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOGUS, slots))
}
pub(crate) fn bogus_decl<I>(slots: I) -> BogusDecl
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    BogusDecl::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOGUS_DECL, slots))
}
pub(crate) fn bogus_expr<I>(slots: I) -> BogusExpr
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    BogusExpr::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOGUS_EXPR, slots))
}
pub(crate) fn bogus_parameter<I>(slots: I) -> BogusParameter
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    BogusParameter::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOGUS_PARAMETER, slots))
}
pub(crate) fn bogus_pat<I>(slots: I) -> BogusPat
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    BogusPat::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOGUS_PAT, slots))
}
pub(crate) fn bogus_type<I>(slots: I) -> BogusType
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    BogusType::unwrap_cast(SyntaxNode::new_detached(SyntaxKind::BOGUS_TYPE, slots))
}
pub(crate) fn bogus_use_group_item<I>(slots: I) -> BogusUseGroupItem
where
    I: IntoIterator<Item = Option<SyntaxElement>>,
    I::IntoIter: ExactSizeIterator,
{
    BogusUseGroupItem::unwrap_cast(SyntaxNode::new_detached(
        SyntaxKind::BOGUS_USE_GROUP_ITEM,
        slots,
    ))
}
