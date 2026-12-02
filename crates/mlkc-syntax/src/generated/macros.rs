//! Generated file, do not edit by hand, see `xtask/codegen`

#[doc = r" Reconstruct an `AstNode` from a `SyntaxNode`"]
#[doc = r""]
#[doc = r" This macro performs a match over the [`kind`](mlkc_rowan::SyntaxNode::kind)"]
#[doc = r" of the provided [`SyntaxNode`](mlkc_rowan::SyntaxNode) and constructs the appropriate"]
#[doc = r" `AstNode` type for it, then executes the provided expression over it."]
#[doc = r""]
#[doc = r" # Examples"]
#[doc = r""]
#[doc = r" ```ignore"]
#[doc = r" map_syntax_node!(syntax_node, node => node.format())"]
#[doc = r" ```"]
#[macro_export]
macro_rules! map_syntax_node {
    ($node:expr, $pattern:pat => $body:expr) => {
        match $node {
            node => {
                match $crate::SyntaxNode::kind(&node) {
                    $crate::SyntaxKind::ADT_CONSTRUCTORS => {
                        let $pattern = unsafe { $crate::AdtConstructors::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ADT_DECL => {
                        let $pattern = unsafe { $crate::AdtDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ADT_FIELDS => {
                        let $pattern = unsafe { $crate::AdtFields::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ARROW_PARAMETER => {
                        let $pattern = unsafe { $crate::ArrowParameter::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ARROW_TYPE => {
                        let $pattern = unsafe { $crate::ArrowType::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ATTRIBUTE => {
                        let $pattern = unsafe { $crate::Attribute::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BIN_EXPR => {
                        let $pattern = unsafe { $crate::BinExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOOL_LITERAL => {
                        let $pattern = unsafe { $crate::BoolLiteral::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CALL_EXPR => {
                        let $pattern = unsafe { $crate::CallExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRUCTOR => {
                        let $pattern = unsafe { $crate::Constructor::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRUCTOR_PAT => {
                        let $pattern = unsafe { $crate::ConstructorPat::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ELSE_BRANCH => {
                        let $pattern = unsafe { $crate::ElseBranch::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::FIELD_EXPR => {
                        let $pattern = unsafe { $crate::FieldExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::FUN_BODY => {
                        let $pattern = unsafe { $crate::FunBody::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::FUN_DECL => {
                        let $pattern = unsafe { $crate::FunDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::FUN_RETURN_TYPE_ANNOTATION => {
                        let $pattern =
                            unsafe { $crate::FunReturnTypeAnnotation::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IF_ARM => {
                        let $pattern = unsafe { $crate::IfArm::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IF_EXPR => {
                        let $pattern = unsafe { $crate::IfExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::INFER_TYPE => {
                        let $pattern = unsafe { $crate::InferType::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::INT_LITERAL => {
                        let $pattern = unsafe { $crate::IntLiteral::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::LAMBDA_EXPR => {
                        let $pattern = unsafe { $crate::LambdaExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::LET_EXPR => {
                        let $pattern = unsafe { $crate::LetExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::LITERAL_PAT => {
                        let $pattern = unsafe { $crate::LiteralPat::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::LOCAL_EXPR => {
                        let $pattern = unsafe { $crate::LocalExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::MATCH_ARM => {
                        let $pattern = unsafe { $crate::MatchArm::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::MATCH_EXPR => {
                        let $pattern = unsafe { $crate::MatchExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::MODULE_PREAMBLE => {
                        let $pattern = unsafe { $crate::ModulePreamble::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::MODULE_ROOT => {
                        let $pattern = unsafe { $crate::ModuleRoot::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::NAME => {
                        let $pattern = unsafe { $crate::Name::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::NAMED_FIELD => {
                        let $pattern = unsafe { $crate::NamedField::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::NAMED_PATTERN_ARGUMENT => {
                        let $pattern = unsafe { $crate::NamedPatternArgument::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PARAMETER => {
                        let $pattern = unsafe { $crate::Parameter::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PARAMETERS => {
                        let $pattern = unsafe { $crate::Parameters::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PAREN_EXPR => {
                        let $pattern = unsafe { $crate::ParenExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PAREN_PAT => {
                        let $pattern = unsafe { $crate::ParenPat::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PAREN_TYPE => {
                        let $pattern = unsafe { $crate::ParenType::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATH => {
                        let $pattern = unsafe { $crate::Path::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATH_EXPR => {
                        let $pattern = unsafe { $crate::PathExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATH_PAT => {
                        let $pattern = unsafe { $crate::PathPat::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATH_QUALIFIER => {
                        let $pattern = unsafe { $crate::PathQualifier::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATH_SEGMENT => {
                        let $pattern = unsafe { $crate::PathSegment::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATH_TYPE => {
                        let $pattern = unsafe { $crate::PathType::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PIPE_EXPR => {
                        let $pattern = unsafe { $crate::PipeExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PLACEHOLDER_EXPR => {
                        let $pattern = unsafe { $crate::PlaceholderExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::POSITIONAL_FIELD => {
                        let $pattern = unsafe { $crate::PositionalField::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PROJECT => {
                        let $pattern = unsafe { $crate::Project::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::STRING_LITERAL => {
                        let $pattern = unsafe { $crate::StringLiteral::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TUPLE_TYPE => {
                        let $pattern = unsafe { $crate::TupleType::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_ALIAS_DECL => {
                        let $pattern = unsafe { $crate::TypeAliasDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_ANNOTATION => {
                        let $pattern = unsafe { $crate::TypeAnnotation::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_ARGS => {
                        let $pattern = unsafe { $crate::TypeArgs::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_LAMBDA => {
                        let $pattern = unsafe { $crate::TypeLambda::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_PARAMETER => {
                        let $pattern = unsafe { $crate::TypeParameter::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_PARAMETER_KIND => {
                        let $pattern = unsafe { $crate::TypeParameterKind::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_PARAMETERS => {
                        let $pattern = unsafe { $crate::TypeParameters::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::UFCS_CALL => {
                        let $pattern = unsafe { $crate::UfcsCall::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::UNARY_EXPR => {
                        let $pattern = unsafe { $crate::UnaryExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::USE_ALIAS => {
                        let $pattern = unsafe { $crate::UseAlias::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::USE_DECL => {
                        let $pattern = unsafe { $crate::UseDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::USE_GROUP => {
                        let $pattern = unsafe { $crate::UseGroup::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::USE_SELF => {
                        let $pattern = unsafe { $crate::UseSelf::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::USE_TREE => {
                        let $pattern = unsafe { $crate::UseTree::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::WILDCARD_PAT => {
                        let $pattern = unsafe { $crate::WildcardPat::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS => {
                        let $pattern = unsafe { $crate::Bogus::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS_DECL => {
                        let $pattern = unsafe { $crate::BogusDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS_EXPR => {
                        let $pattern = unsafe { $crate::BogusExpr::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS_PARAMETER => {
                        let $pattern = unsafe { $crate::BogusParameter::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS_PAT => {
                        let $pattern = unsafe { $crate::BogusPat::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS_TYPE => {
                        let $pattern = unsafe { $crate::BogusType::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::BOGUS_USE_GROUP_ITEM => {
                        let $pattern = unsafe { $crate::BogusUseGroupItem::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ADT_FIELD_LIST => {
                        let $pattern = unsafe { $crate::AdtFieldList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ARGUMENT_LIST => {
                        let $pattern = unsafe { $crate::ArgumentList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ATTRIBUTE_LIST => {
                        let $pattern = unsafe { $crate::AttributeList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRUCTOR_LIST => {
                        let $pattern = unsafe { $crate::ConstructorList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IF_ARM_LIST => {
                        let $pattern = unsafe { $crate::IfArmList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::LAMBDA_PARAMETER_LIST => {
                        let $pattern = unsafe { $crate::LambdaParameterList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::MATCH_ARM_LIST => {
                        let $pattern = unsafe { $crate::MatchArmList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::MODULE_ITEM_LIST => {
                        let $pattern = unsafe { $crate::ModuleItemList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PARAMETER_LIST => {
                        let $pattern = unsafe { $crate::ParameterList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::PATTERN_ARGUMENT_LIST => {
                        let $pattern = unsafe { $crate::PatternArgumentList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_ARG_LIST => {
                        let $pattern = unsafe { $crate::TypeArgList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_LIST => {
                        let $pattern = unsafe { $crate::TypeList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::TYPE_PARAMETER_LIST => {
                        let $pattern = unsafe { $crate::TypeParameterList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::USE_GROUP_ITEM_LIST => {
                        let $pattern = unsafe { $crate::UseGroupItemList::new_unchecked(node) };
                        $body
                    },
                    _ => unreachable!(),
                }
            },
        }
    };
}
pub(crate) use map_syntax_node;
