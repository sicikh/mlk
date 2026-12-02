//! Generated file, do not edit by hand, see `xtask/codegen`

#![allow(bad_style, missing_docs, unreachable_pub)]
#[doc = r" The kind of syntax node, e.g. `IDENT`, `FUNCTION_KW`, or `FOR_STMT`."]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u16)]
pub enum SyntaxKind {
    #[doc(hidden)]
    TOMBSTONE,
    #[doc = r" Marks the end of the file. May have trivia attached"]
    EOF,
    #[doc = r" Any Unicode BOM character that may be present at the start of"]
    #[doc = r" a file."]
    UNICODE_BOM,
    DOT,
    COMMA,
    L_CURLY,
    R_CURLY,
    HASH,
    L_PAREN,
    R_PAREN,
    L_BRACK,
    R_BRACK,
    COLON,
    COLON_COLON,
    SEMICOLON,
    EQ,
    FAT_ARROW,
    ARROW,
    UNDERSCORE,
    QUESTION,
    PLUS,
    MINUS,
    STAR,
    SLASH,
    EQ2,
    BANG_EQ,
    LT,
    GT,
    LT_EQ,
    GT_EQ,
    AND2,
    OR2,
    PIPE_BAR,
    PIPE,
    AS_KW,
    CLASS_KW,
    DATA_KW,
    ELIF_KW,
    ELSE_KW,
    END_KW,
    EXPLICIT_KW,
    FALSE_KW,
    FN_KW,
    FUN_KW,
    IF_KW,
    IMPL_KW,
    IN_KW,
    LET_KW,
    LOCAL_KW,
    MATCH_KW,
    MODULE_KW,
    PRIVATE_KW,
    PROJECT_KW,
    PUB_KW,
    REQUIRED_KW,
    SELF_KW,
    THEN_KW,
    TRUE_KW,
    TYPE_KW,
    USE_KW,
    WITH_KW,
    INT_LITERAL,
    STRING_LITERAL,
    ERROR_TOKEN,
    IDENT,
    WHITESPACE,
    NEWLINE,
    COMMENT,
    MULTILINE_COMMENT,
    NAME,
    PATH,
    PATH_QUALIFIER,
    PATH_SEGMENT,
    PATH_ROOT,
    PROJECT,
    TYPE_ARGS,
    TYPE_ARG_LIST,
    TYPE_PARAMETERS,
    TYPE_PARAMETER_LIST,
    TYPE_PARAMETER,
    TYPE_PARAMETER_KIND,
    MODULE_ROOT,
    MODULE_PREAMBLE,
    MODULE_ITEM_LIST,
    MODULE_ITEM,
    ATTRIBUTE_LIST,
    ATTRIBUTE,
    ADT_DECL,
    TYPE_ALIAS_DECL,
    CLASS_DECL,
    SUPERCLASS_LIST,
    CLASS_MEMBER_LIST,
    CLASS_MEMBER,
    ASSOC_TYPE_DECL,
    ASSOC_TYPE_EQUATION,
    REQUIRED_DECL,
    REQUIRED_FORMULA,
    REQUIRED_NAME,
    REQUIRED_GROUP,
    REQUIRED_CONJUNCTION,
    REQUIRED_DISJUNCTION,
    IMPL_DECL,
    IMPL_BODY,
    IMPL_MEMBERS,
    IMPL_MEMBER_LIST,
    IMPL_MEMBER,
    IMPL_ENTRY,
    DERIVING_CLAUSE,
    DERIVING_LIST,
    DERIVE_ENTRY,
    CONSTRAINT_LIST,
    CONSTRAINT_LIST_INNER,
    CONSTRAINT,
    CONSTRAINT_BINDER,
    CONSTRAINT_EQUATION,
    DICTIONARY_LIST,
    DICTIONARY_ENTRY_LIST,
    DICTIONARY_ENTRY,
    DICTIONARY_ENTRY_NAMED,
    ENTRY,
    ADT_FIELDS,
    ADT_FIELD_LIST,
    ADT_FIELD,
    NAMED_FIELD,
    POSITIONAL_FIELD,
    ADT_CONSTRUCTORS,
    CONSTRUCTOR_LIST,
    CONSTRUCTOR,
    FUN_DECL,
    USE_DECL,
    USE_TREE,
    USE_GROUP,
    USE_GROUP_ITEM_LIST,
    USE_GROUP_ITEM,
    USE_SELF,
    USE_ALIAS,
    FUN_RETURN_TYPE_ANNOTATION,
    FUN_BODY,
    PARAMETERS,
    PARAMETER_LIST,
    ANY_PARAMETER,
    PARAMETER,
    TYPE_ANNOTATION,
    EXPR,
    LITERAL,
    BOOL_LITERAL,
    PATH_EXPR,
    CALL_EXPR,
    UFCS_CALL,
    FIELD_EXPR,
    ARGUMENT_LIST,
    UNARY_EXPR,
    BIN_EXPR,
    PIPE_EXPR,
    PLACEHOLDER_EXPR,
    IF_EXPR,
    ELSE_BRANCH,
    IF_ARM_LIST,
    IF_ARM,
    LET_EXPR,
    LAMBDA_EXPR,
    LAMBDA_PARAMETER_LIST,
    LOCAL_EXPR,
    MATCH_EXPR,
    MATCH_ARM_LIST,
    MATCH_ARM,
    PAREN_EXPR,
    TYPE,
    TYPE_LAMBDA,
    IMPL_TYPE,
    ARROW_TYPE,
    ARROW_PARAMETER_LIST,
    ARROW_PARAMETER,
    TUPLE_TYPE,
    TYPE_LIST,
    PATH_TYPE,
    INFER_TYPE,
    PAREN_TYPE,
    PAT,
    LITERAL_PAT,
    PATH_PAT,
    CONSTRUCTOR_PAT,
    PATTERN_ARGUMENT_LIST,
    PATTERN_ARGUMENT,
    NAMED_PATTERN_ARGUMENT,
    PAREN_PAT,
    WILDCARD_PAT,
    BOGUS,
    BOGUS_DECL,
    BOGUS_CLASS_MEMBER,
    BOGUS_EXPR,
    BOGUS_IMPL_MEMBER,
    BOGUS_PARAMETER,
    BOGUS_PAT,
    BOGUS_TYPE,
    BOGUS_USE_GROUP_ITEM,
    #[doc(hidden)]
    __LAST,
}
#[cfg_attr(
    not(test),
    expect(
        clippy::enum_glob_use,
        reason = "the implementation names the variants of the kind it is written for"
    )
)]
use self::SyntaxKind::*;
impl SyntaxKind {
    pub const fn is_punct(self) -> bool {
        matches!(
            self,
            DOT | COMMA
                | L_CURLY
                | R_CURLY
                | HASH
                | L_PAREN
                | R_PAREN
                | L_BRACK
                | R_BRACK
                | COLON
                | COLON_COLON
                | SEMICOLON
                | EQ
                | FAT_ARROW
                | ARROW
                | UNDERSCORE
                | QUESTION
                | PLUS
                | MINUS
                | STAR
                | SLASH
                | EQ2
                | BANG_EQ
                | LT
                | GT
                | LT_EQ
                | GT_EQ
                | AND2
                | OR2
                | PIPE_BAR
                | PIPE
        )
    }
    pub const fn is_literal(self) -> bool {
        matches!(self, INT_LITERAL | STRING_LITERAL)
    }
    pub const fn is_list(self) -> bool {
        matches!(
            self,
            TYPE_ARG_LIST
                | TYPE_PARAMETER_LIST
                | MODULE_ITEM_LIST
                | ATTRIBUTE_LIST
                | SUPERCLASS_LIST
                | CLASS_MEMBER_LIST
                | IMPL_MEMBER_LIST
                | DERIVING_LIST
                | CONSTRAINT_LIST
                | DICTIONARY_LIST
                | DICTIONARY_ENTRY_LIST
                | ADT_FIELD_LIST
                | CONSTRUCTOR_LIST
                | USE_GROUP_ITEM_LIST
                | PARAMETER_LIST
                | ARGUMENT_LIST
                | IF_ARM_LIST
                | LAMBDA_PARAMETER_LIST
                | MATCH_ARM_LIST
                | ARROW_PARAMETER_LIST
                | TYPE_LIST
                | PATTERN_ARGUMENT_LIST
        )
    }
    pub fn from_keyword(ident: &str) -> Option<Self> {
        let kw = match ident {
            "as" => AS_KW,
            "class" => CLASS_KW,
            "data" => DATA_KW,
            "elif" => ELIF_KW,
            "else" => ELSE_KW,
            "end" => END_KW,
            "explicit" => EXPLICIT_KW,
            "false" => FALSE_KW,
            "fn" => FN_KW,
            "fun" => FUN_KW,
            "if" => IF_KW,
            "impl" => IMPL_KW,
            "in" => IN_KW,
            "let" => LET_KW,
            "local" => LOCAL_KW,
            "match" => MATCH_KW,
            "module" => MODULE_KW,
            "private" => PRIVATE_KW,
            "project" => PROJECT_KW,
            "pub" => PUB_KW,
            "required" => REQUIRED_KW,
            "self" => SELF_KW,
            "then" => THEN_KW,
            "true" => TRUE_KW,
            "type" => TYPE_KW,
            "use" => USE_KW,
            "with" => WITH_KW,
            _ => return None,
        };
        Some(kw)
    }
    pub const fn to_string(&self) -> Option<&'static str> {
        let tok = match self {
            DOT => ".",
            COMMA => ",",
            L_CURLY => "{",
            R_CURLY => "}",
            HASH => "#",
            L_PAREN => "(",
            R_PAREN => ")",
            L_BRACK => "[",
            R_BRACK => "]",
            COLON => ":",
            COLON_COLON => "::",
            SEMICOLON => ";",
            EQ => "=",
            FAT_ARROW => "=>",
            ARROW => "->",
            UNDERSCORE => "_",
            QUESTION => "?",
            PLUS => "+",
            MINUS => "-",
            STAR => "*",
            SLASH => "/",
            EQ2 => "==",
            BANG_EQ => "!=",
            LT => "<",
            GT => ">",
            LT_EQ => "<=",
            GT_EQ => ">=",
            AND2 => "&&",
            OR2 => "||",
            PIPE_BAR => "|",
            PIPE => "|>",
            AS_KW => "as",
            CLASS_KW => "class",
            DATA_KW => "data",
            ELIF_KW => "elif",
            ELSE_KW => "else",
            END_KW => "end",
            EXPLICIT_KW => "explicit",
            FALSE_KW => "false",
            FN_KW => "fn",
            FUN_KW => "fun",
            IF_KW => "if",
            IMPL_KW => "impl",
            IN_KW => "in",
            LET_KW => "let",
            LOCAL_KW => "local",
            MATCH_KW => "match",
            MODULE_KW => "module",
            PRIVATE_KW => "private",
            PROJECT_KW => "project",
            PUB_KW => "pub",
            REQUIRED_KW => "required",
            SELF_KW => "self",
            THEN_KW => "then",
            TRUE_KW => "true",
            TYPE_KW => "type",
            USE_KW => "use",
            WITH_KW => "with",
            EOF => "",
            _ => return None,
        };
        Some(tok)
    }
}
#[doc = r" Utility macro for creating a `SyntaxKind` through simple macro syntax"]
#[macro_export]
macro_rules ! T { [.] => { $ crate :: SyntaxKind :: DOT } ; [,] => { $ crate :: SyntaxKind :: COMMA } ; ['{'] => { $ crate :: SyntaxKind :: L_CURLY } ; ['}'] => { $ crate :: SyntaxKind :: R_CURLY } ; [#] => { $ crate :: SyntaxKind :: HASH } ; ['('] => { $ crate :: SyntaxKind :: L_PAREN } ; [')'] => { $ crate :: SyntaxKind :: R_PAREN } ; ['['] => { $ crate :: SyntaxKind :: L_BRACK } ; [']'] => { $ crate :: SyntaxKind :: R_BRACK } ; [:] => { $ crate :: SyntaxKind :: COLON } ; [::] => { $ crate :: SyntaxKind :: COLON_COLON } ; [;] => { $ crate :: SyntaxKind :: SEMICOLON } ; [=] => { $ crate :: SyntaxKind :: EQ } ; [=>] => { $ crate :: SyntaxKind :: FAT_ARROW } ; [->] => { $ crate :: SyntaxKind :: ARROW } ; ["_"] => { $ crate :: SyntaxKind :: UNDERSCORE } ; [?] => { $ crate :: SyntaxKind :: QUESTION } ; [+] => { $ crate :: SyntaxKind :: PLUS } ; [-] => { $ crate :: SyntaxKind :: MINUS } ; [*] => { $ crate :: SyntaxKind :: STAR } ; [/] => { $ crate :: SyntaxKind :: SLASH } ; [==] => { $ crate :: SyntaxKind :: EQ2 } ; [!=] => { $ crate :: SyntaxKind :: BANG_EQ } ; [<] => { $ crate :: SyntaxKind :: LT } ; [>] => { $ crate :: SyntaxKind :: GT } ; [<=] => { $ crate :: SyntaxKind :: LT_EQ } ; [>=] => { $ crate :: SyntaxKind :: GT_EQ } ; [&&] => { $ crate :: SyntaxKind :: AND2 } ; [||] => { $ crate :: SyntaxKind :: OR2 } ; [|] => { $ crate :: SyntaxKind :: PIPE_BAR } ; [|>] => { $ crate :: SyntaxKind :: PIPE } ; [as] => { $ crate :: SyntaxKind :: AS_KW } ; [class] => { $ crate :: SyntaxKind :: CLASS_KW } ; [data] => { $ crate :: SyntaxKind :: DATA_KW } ; [elif] => { $ crate :: SyntaxKind :: ELIF_KW } ; [else] => { $ crate :: SyntaxKind :: ELSE_KW } ; [end] => { $ crate :: SyntaxKind :: END_KW } ; [explicit] => { $ crate :: SyntaxKind :: EXPLICIT_KW } ; [false] => { $ crate :: SyntaxKind :: FALSE_KW } ; [fn] => { $ crate :: SyntaxKind :: FN_KW } ; [fun] => { $ crate :: SyntaxKind :: FUN_KW } ; [if] => { $ crate :: SyntaxKind :: IF_KW } ; [impl] => { $ crate :: SyntaxKind :: IMPL_KW } ; [in] => { $ crate :: SyntaxKind :: IN_KW } ; [let] => { $ crate :: SyntaxKind :: LET_KW } ; [local] => { $ crate :: SyntaxKind :: LOCAL_KW } ; [match] => { $ crate :: SyntaxKind :: MATCH_KW } ; [module] => { $ crate :: SyntaxKind :: MODULE_KW } ; [private] => { $ crate :: SyntaxKind :: PRIVATE_KW } ; [project] => { $ crate :: SyntaxKind :: PROJECT_KW } ; [pub] => { $ crate :: SyntaxKind :: PUB_KW } ; [required] => { $ crate :: SyntaxKind :: REQUIRED_KW } ; [self] => { $ crate :: SyntaxKind :: SELF_KW } ; [then] => { $ crate :: SyntaxKind :: THEN_KW } ; [true] => { $ crate :: SyntaxKind :: TRUE_KW } ; [type] => { $ crate :: SyntaxKind :: TYPE_KW } ; [use] => { $ crate :: SyntaxKind :: USE_KW } ; [with] => { $ crate :: SyntaxKind :: WITH_KW } ; [ident] => { $ crate :: SyntaxKind :: IDENT } ; [EOF] => { $ crate :: SyntaxKind :: EOF } ; [UNICODE_BOM] => { $ crate :: SyntaxKind :: UNICODE_BOM } ; }
