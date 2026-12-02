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
                    $crate::SyntaxKind::ASSOC_TYPE_DECL => {
                        let $pattern = unsafe { $crate::AssocTypeDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ASSOC_TYPE_EQUATION => {
                        let $pattern = unsafe { $crate::AssocTypeEquation::new_unchecked(node) };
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
                    $crate::SyntaxKind::CLASS_DECL => {
                        let $pattern = unsafe { $crate::ClassDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRAINT_BINDER => {
                        let $pattern = unsafe { $crate::ConstraintBinder::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRAINT_EQUATION => {
                        let $pattern = unsafe { $crate::ConstraintEquation::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRAINT_LIST => {
                        let $pattern = unsafe { $crate::ConstraintList::new_unchecked(node) };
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
                    $crate::SyntaxKind::DERIVE_ENTRY => {
                        let $pattern = unsafe { $crate::DeriveEntry::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::DERIVING_CLAUSE => {
                        let $pattern = unsafe { $crate::DerivingClause::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::DICTIONARY_ENTRY_NAMED => {
                        let $pattern = unsafe { $crate::DictionaryEntryNamed::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::DICTIONARY_LIST => {
                        let $pattern = unsafe { $crate::DictionaryList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ELSE_BRANCH => {
                        let $pattern = unsafe { $crate::ElseBranch::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::ENTRY => {
                        let $pattern = unsafe { $crate::Entry::new_unchecked(node) };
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
                    $crate::SyntaxKind::IMPL_DECL => {
                        let $pattern = unsafe { $crate::ImplDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IMPL_ENTRY => {
                        let $pattern = unsafe { $crate::ImplEntry::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IMPL_MEMBERS => {
                        let $pattern = unsafe { $crate::ImplMembers::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IMPL_TYPE => {
                        let $pattern = unsafe { $crate::ImplType::new_unchecked(node) };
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
                    $crate::SyntaxKind::REQUIRED_CONJUNCTION => {
                        let $pattern = unsafe { $crate::RequiredConjunction::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::REQUIRED_DECL => {
                        let $pattern = unsafe { $crate::RequiredDecl::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::REQUIRED_DISJUNCTION => {
                        let $pattern = unsafe { $crate::RequiredDisjunction::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::REQUIRED_GROUP => {
                        let $pattern = unsafe { $crate::RequiredGroup::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::REQUIRED_NAME => {
                        let $pattern = unsafe { $crate::RequiredName::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::STRING_LITERAL => {
                        let $pattern = unsafe { $crate::StringLiteral::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::SUPERCLASS_LIST => {
                        let $pattern = unsafe { $crate::SuperclassList::new_unchecked(node) };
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
                    $crate::SyntaxKind::BOGUS_CLASS_MEMBER => {
                        let $pattern = unsafe { $crate::BogusClassMember::new_unchecked(node) };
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
                    $crate::SyntaxKind::BOGUS_IMPL_MEMBER => {
                        let $pattern = unsafe { $crate::BogusImplMember::new_unchecked(node) };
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
                    $crate::SyntaxKind::CLASS_MEMBER_LIST => {
                        let $pattern = unsafe { $crate::ClassMemberList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRAINT_LIST_INNER => {
                        let $pattern = unsafe { $crate::ConstraintListInner::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::CONSTRUCTOR_LIST => {
                        let $pattern = unsafe { $crate::ConstructorList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::DERIVING_LIST => {
                        let $pattern = unsafe { $crate::DerivingList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::DICTIONARY_ENTRY_LIST => {
                        let $pattern = unsafe { $crate::DictionaryEntryList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IF_ARM_LIST => {
                        let $pattern = unsafe { $crate::IfArmList::new_unchecked(node) };
                        $body
                    },
                    $crate::SyntaxKind::IMPL_MEMBER_LIST => {
                        let $pattern = unsafe { $crate::ImplMemberList::new_unchecked(node) };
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
