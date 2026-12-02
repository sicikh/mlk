//! The module: the root of the tree and the items it holds.

use mlkc_parser_core::{
    parse_lists::{ParseNodeList, ParseSeparatedList},
    parse_recovery::{ParseRecoveryTokenSet, RecoveryResult},
    parsed_syntax::ParsedSyntax::{self, Present},
    prelude::*,
};
use mlkc_syntax::{
    SyntaxKind::{
        self, ADT_CONSTRUCTORS, ADT_DECL, ADT_FIELD_LIST, ADT_FIELDS, BOGUS_DECL, BOGUS_PARAMETER,
        BOGUS_TYPE, BOGUS_USE_GROUP_ITEM, CONSTRUCTOR, CONSTRUCTOR_LIST, DATA_KW, FUN_BODY,
        FUN_DECL, FUN_KW, FUN_RETURN_TYPE_ANNOTATION, HASH, IDENT, L_BRACK, MODULE_ITEM_LIST,
        MODULE_KW, MODULE_PREAMBLE, MODULE_ROOT, NAMED_FIELD, PARAMETER, PARAMETER_LIST,
        PARAMETERS, POSITIONAL_FIELD, R_BRACK, TYPE_ALIAS_DECL, TYPE_ANNOTATION, TYPE_KW,
        TYPE_PARAMETER, TYPE_PARAMETER_KIND, TYPE_PARAMETER_LIST, TYPE_PARAMETERS, USE_ALIAS,
        USE_DECL, USE_GROUP, USE_GROUP_ITEM_LIST, USE_SELF, USE_TREE,
    },
    T,
};

use crate::{
    parser::MlkParser,
    syntax::{
        attribute::{is_at_declaration, parse_attribute_list, parse_visibility},
        auxiliary::parse_name,
        class::{
            is_at_deriving, is_at_impl, parse_class_decl, parse_constraint_list,
            parse_deriving_clause, parse_impl_decl,
        },
        expr::parse_expr,
        parse_error::{
            alias_after_a_group, expected_constructor, expected_declaration, expected_expr,
            expected_field, expected_import_name, expected_name, expected_parameter,
            expected_parameters, expected_path, expected_type, expected_type_parameter,
        },
        pat::parse_pat_or_recover,
        ty::{parse_path, parse_type, parse_use_path},
    },
};

/// The tokens a broken module item is recovered at: the start of the next declaration or
/// import, which is `#`, `pub`, or the keyword of one of the items the language has.
const MODULE_ITEM_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![
    T![#],
    T![pub],
    T![fun],
    T![data],
    T![type],
    T![class],
    T![impl],
    T![use]
];

/// The tokens a broken parameter is recovered at: the end of the parameter it was written
/// in, or the end of the list it belongs to.
const PARAMETER_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T![')']];

/// The tokens a broken name of a group is recovered at: the end of the name it was written
/// in, or the end of the group it belongs to.
const USE_GROUP_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T!['}']];

/// The tokens a broken type parameter is recovered at: the parameter after it, or the end of
/// the list it belongs to.
const TYPE_PARAMETER_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T![']']];

/// The tokens a broken field of a data declaration is recovered at: the end of the field it
/// was written in, or the end of the list it belongs to.
const ADT_FIELD_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T![')']];

/// The tokens after a list of constructors: the declaration ends where the next item starts,
/// which is an item of a module or the `in` of a `local`.
const CONSTRUCTOR_END_SET: TokenSet<SyntaxKind> = token_set![
    T![in],
    T![#],
    T![pub],
    T![fun],
    T![data],
    T![type],
    T![class],
    T![impl],
    T![use]
];

/// The tokens a broken constructor is recovered at: the constructor that follows it, or the
/// end of the declaration it belongs to.
const CONSTRUCTOR_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![
    T![|],
    T![in],
    T![#],
    T![pub],
    T![fun],
    T![data],
    T![type],
    T![class],
    T![impl],
    T![use]
];

/// Parses the root of the tree: the byte order mark if the file has one, the preamble of the
/// module, the items of the module, and the end of the file.
// test mlk a_module_declares_the_path_it_is_of
// module project::main-module
//
// fun main(): Int =
//     1
pub(crate) fn parse_module_root(p: &mut MlkParser) -> CompletedMarker {
    let m = p.start();

    // The mark is a token of the tree rather than trivia: it is the first thing in the
    // file, and a file that has it is written differently from one that does not.
    p.eat(T![UNICODE_BOM]);

    parse_module_preamble(p).ok();

    ModuleItemListParse.parse_list(p);

    // The list stops at the end of the file, so this eats the token the list left behind:
    // the tree holds the end of the file, and the parser is the one that knows where it is.
    p.expect(T![EOF]);

    m.complete(p, MODULE_ROOT)
}

/// Parses the preamble of a module: the path it declares itself as.
///
/// A module is written in a file, and the preamble is the path of that file in the project:
/// `module project::main-module`. A file that has no preamble declares no path, and the
/// project it belongs to is what says what it is called.
///
/// The attributes a module carries are written in front of the keyword, and an attribute list
/// belongs to the preamble only when the keyword follows it: the same `#[name]` in front of a
/// declaration is the declaration's own ([`is_at_declaration`]).
// test mlk a_module_may_carry_an_attribute
// #[no-prelude]
// module project::main-module
//
// fun main(): Int =
//     1
//
// test mlk an_attribute_belongs_to_the_declaration_it_stands_in_front_of
// #[builtin]
// data Unit
fn parse_module_preamble(p: &mut MlkParser) -> ParsedSyntax {
    if !at_module_preamble(p) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_attribute_list(p);
    p.bump(T![module]);
    parse_path(p).or_add_diagnostic(p, expected_path);

    Present(m.complete(p, MODULE_PREAMBLE))
}

/// Whether the parser is at the preamble of a module: the keyword, or the attributes written
/// in front of it.
///
/// The keyword cannot simply be looked at when the preamble starts with `#`, because the same
/// attribute list could belong to the declaration that follows it. Walking the attributes is
/// possible because an attribute is always `#[`, a name, and `]`, and an attribute list that
/// is not followed by the keyword is the next item's, which is what the caller reads it as.
fn at_module_preamble(p: &mut MlkParser) -> bool {
    let mut index = 0;

    while p.nth_at(index, HASH)
        && p.nth_at(index + 1, L_BRACK)
        && p.nth_at(index + 2, IDENT)
        && p.nth_at(index + 3, R_BRACK)
    {
        index += 4;
    }

    p.nth_at(index, MODULE_KW)
}

/// The items of a module.
struct ModuleItemListParse;

impl ParseNodeList for ModuleItemListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = MODULE_ITEM_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_module_item(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![EOF])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_DECL, MODULE_ITEM_RECOVERY_SET),
            expected_declaration,
        )
    }
}

/// Whether the parser is at a single item of a module.
pub(crate) fn parse_module_item(p: &mut MlkParser) -> ParsedSyntax {
    if is_at_use(p) {
        parse_use_decl(p)
    } else if is_at_declaration(p, FUN_KW) {
        parse_fun_decl(p)
    } else if is_at_declaration(p, DATA_KW) {
        parse_adt_decl(p)
    } else if is_at_declaration(p, TYPE_KW) {
        parse_type_alias_decl(p)
    } else if is_at_declaration(p, T![class]) {
        parse_class_decl(p)
    } else if is_at_impl(p) {
        parse_impl_decl(p)
    } else {
        ParsedSyntax::Absent
    }
}

/// Whether the parser is at an import: `use`, possibly with `pub` in front of it.
///
/// An import carries no attributes, so this is not [`is_at_declaration`]: a `#` in front of a
/// `use` is a mistake the reader made, and the tokens of it are foreign to an import.
fn is_at_use(p: &mut MlkParser) -> bool {
    p.at(T![use]) || (p.at(T![pub]) && p.nth_at(1, T![use]))
}

/// Parses an import: a tree of names the module takes from the project.
// test mlk an_import_brings_a_name_in
// use std::core::Int
//
// test mlk an_import_may_be_renamed
// use std::core::Int as Integer
//
// test mlk an_import_may_be_public
// pub use std::core::Int
//
// test mlk an_import_takes_the_names_of_a_group_from_the_path_before_it
// use std::{core::{Int, Float}, prelude::{self, String}}
fn parse_use_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_use(p) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_visibility(p);
    p.expect(T![use]);
    parse_use_tree(p, true).or_add_diagnostic(p, expected_path);

    Present(m.complete(p, USE_DECL))
}

/// Parses one node of an import tree: the path it is written as, the names it takes from that
/// path, and the name it is brought in under.
///
/// `root` says whether the path may be rooted at the project keyword, which is what the path
/// an import begins with may be: a name inside a group is read inside the path before it, and
/// the keyword there is a mistake ([`parse_use_path`]).
fn parse_use_tree(p: &mut MlkParser, root: bool) -> ParsedSyntax {
    let path = parse_use_path(p, root);

    if path.is_absent() {
        return ParsedSyntax::Absent;
    }

    let m = path.precede(p);
    let group = parse_use_group(p);

    // What a tree brings in under a name is one name, and the names of a group are written
    // inside it: `use a::{b} as c` renames nothing, and the tokens stay where they are written.
    if group.is_present() && p.at(T![as]) {
        let diagnostic = alias_after_a_group(p, p.cur_range());
        p.error(diagnostic);
    }

    parse_use_alias(p).ok();

    Present(m.complete(p, USE_TREE))
}

/// Parses the names an import tree takes from the path before it: `::{Map, Set}`.
fn parse_use_group(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![::]) || !p.nth_at(1, T!['{']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![::]);
    p.bump(T!['{']);
    UseGroupItemListParse.parse_list(p);
    p.expect(T!['}']);

    Present(m.complete(p, USE_GROUP))
}

/// The names a group takes from the path it is written after.
///
/// The list may be empty: a group that takes nothing is written `use a::{}`, which is the same
/// as writing nothing at all, and which the language reads as written.
struct UseGroupItemListParse;

impl ParseSeparatedList for UseGroupItemListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = USE_GROUP_ITEM_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_use_group_item(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T!['}'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_USE_GROUP_ITEM, USE_GROUP_RECOVERY_SET),
            expected_import_name,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }
}

/// Parses one name a group takes: a tree of its own, or the keyword `self` for the path the
/// group is written after.
fn parse_use_group_item(p: &mut MlkParser) -> ParsedSyntax {
    if p.at(T![self]) {
        return parse_use_self(p);
    }

    parse_use_tree(p, false)
}

/// Parses the keyword `self`: the path the group it is written in is written after.
// test mlk a_group_may_take_the_path_it_is_written_after
// use std::prelude::{self, Int}
fn parse_use_self(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![self]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![self]);
    parse_use_alias(p).ok();

    Present(m.complete(p, USE_SELF))
}

/// Parses the name an import tree is brought in under: `as name`.
fn parse_use_alias(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![as]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![as]);
    parse_name(p).or_add_diagnostic(p, expected_name);

    Present(m.complete(p, USE_ALIAS))
}

/// Parses a function declaration.
///
/// Everything but the name and the parameter list is optional: a declaration that is only
/// an interface — a builtin, an external function — has neither a return type nor a body.
// test mlk a_function_of_the_prelude_has_no_body
// #[builtin]
// fun size-of(value: Int): Int
//
// test mlk a_function_has_a_body_holding_an_expression
// fun main(): Int =
//     42
//
// test mlk a_function_may_take_no_arguments_and_return_nothing
// fun main() =
//     42
//
// test mlk a_function_may_be_public
// pub fun main(): Int =
//     42
pub(crate) fn parse_fun_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_declaration(p, FUN_KW) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_attribute_list(p);
    parse_visibility(p);
    p.expect(T![fun]);
    parse_name(p).or_add_diagnostic(p, expected_name);
    parse_type_parameters(p).ok();
    parse_constraint_list(p).ok();
    parse_parameters(p).or_add_diagnostic(p, expected_parameters);
    parse_fun_return_type_annotation(p).ok();
    parse_fun_body(p).ok();

    Present(m.complete(p, FUN_DECL))
}

/// Parses a type declaration: the four forms it has.
///
/// The fields written after the name are the header fields, and the constructors written after
/// the `=` are the alternatives the values of the type are made of. A declaration with fields
/// and no constructors declares one constructor named after the type, and a declaration with
/// neither declares no values at all.
// test mlk an_adt_declaration_names_a_type
// #[builtin]
// data Unit
//
// test mlk an_adt_declaration_may_be_public
// pub data Unit
//
// test mlk a_data_declaration_may_declare_its_fields
// data Person(name: String, age: Int)
//
// test mlk a_data_declaration_may_declare_its_constructors
// data Expr = Var(String) | Bin(lhs: Expr, op: String, rhs: Expr)
//
// test mlk a_data_declaration_may_declare_header_fields_and_constructors
// data Animal(name: String) = Dog(age: Int) | Cat(lives: Int)
//
// test mlk a_constructor_may_be_a_bare_name
// data Color = Red | Green | Blue
//
// test mlk the_first_constructor_may_be_written_after_a_bar
// data Color =
//     | Red
//     | Green
//
// test mlk a_constructor_may_declare_named_fields
// data Shape = Rect(width: Int, height: Int) | Circle(radius: Int)
fn parse_adt_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_declaration(p, DATA_KW) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_attribute_list(p);
    parse_visibility(p);
    p.expect(T![data]);
    parse_name(p).or_add_diagnostic(p, expected_name);

    parse_type_parameters(p).ok();
    parse_adt_fields(p).ok();
    parse_adt_constructors(p).ok();
    parse_deriving_clause(p).ok();

    Present(m.complete(p, ADT_DECL))
}

/// Parses a type alias: `type Name[params] = Ty` ([ADR-0034]).
///
/// An alias is transparent, and its parameters are the ones the right side is written with.
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
// test mlk a_type_alias_names_a_type
// type Count = Int
//
// test mlk a_type_alias_may_take_parameters
// type Mapper[a, b] = (a) -> b
fn parse_type_alias_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_declaration(p, TYPE_KW) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_attribute_list(p);
    parse_visibility(p);
    p.expect(T![type]);
    parse_name(p).or_add_diagnostic(p, expected_name);

    parse_type_parameters(p).ok();

    p.expect(T![=]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, TYPE_ALIAS_DECL))
}

/// Parses the parameters a data type is applied to: `Option[a]`.
pub(crate) fn parse_type_parameters(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['[']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['[']);
    TypeParameterListParse.parse_list(p);
    p.expect(T![']']);

    Present(m.complete(p, TYPE_PARAMETERS))
}

/// The parameters of a data type: `[a, b : Type]`.
struct TypeParameterListParse;

impl ParseSeparatedList for TypeParameterListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = TYPE_PARAMETER_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_type_parameter(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![']'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_TYPE, TYPE_PARAMETER_RECOVERY_SET),
            expected_type_parameter,
        )
    }

    fn allow_empty(&self) -> bool {
        false
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// Parses one parameter of a data type: a name, and the kind it stands for if one is written.
fn parse_type_parameter(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(IDENT) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_name(p).ok();

    if p.at(T![:]) {
        let kind = p.start();

        p.bump(T![:]);
        parse_type(p).or_add_diagnostic(p, expected_type);
        kind.complete(p, TYPE_PARAMETER_KIND);
    }

    Present(m.complete(p, TYPE_PARAMETER))
}

/// Parses the fields written after the name of a data declaration, parentheses included.
fn parse_adt_fields(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['(']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['(']);
    AdtFieldListParse.parse_list(p);
    p.expect(T![')']);

    Present(m.complete(p, ADT_FIELDS))
}

/// The fields of a data declaration or of a constructor: `(name: String, age: Int)`.
///
/// A field list is not empty: a constructor with no fields is a bare name, and a data type
/// with no fields is the empty type. The list reports a field where none is written, which is
/// what makes `data T()` and `C()` mistakes rather than shapes of their own.
struct AdtFieldListParse;

impl ParseSeparatedList for AdtFieldListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = ADT_FIELD_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_adt_field(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![')'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_TYPE, ADT_FIELD_RECOVERY_SET),
            expected_field,
        )
    }

    fn allow_empty(&self) -> bool {
        false
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// Parses one field: a name and a type, or just a type.
///
/// A field is named when a name is followed by a `:`, and positional otherwise. The colon is
/// what tells the two apart: a type is a path, and a path starts with a name as well.
fn parse_adt_field(p: &mut MlkParser) -> ParsedSyntax {
    if p.at(IDENT) && p.nth_at(1, T![:]) {
        let m = p.start();

        parse_name(p).ok();
        p.expect(T![:]);
        parse_type(p).or_add_diagnostic(p, expected_type);

        return Present(m.complete(p, NAMED_FIELD));
    }

    parse_type(p).map(|ty| ty.precede(p).complete(p, POSITIONAL_FIELD))
}

/// Parses the constructors of a data declaration: `= Var(String) | Bin(Expr, String, Expr)`.
///
/// The leading `|` is optional, and it is written when the constructors span lines. It belongs
/// to the node that holds the `=`, not to the list: the list is the constructors and the bars
/// between them.
fn parse_adt_constructors(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![=]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![=]);
    p.eat(T![|]);
    ConstructorListParse.parse_list(p);

    Present(m.complete(p, ADT_CONSTRUCTORS))
}

/// The constructors of a data declaration, separated by `|`.
///
/// The list is not empty: a declaration that has an `=` declares at least one constructor.
struct ConstructorListParse;

impl ParseSeparatedList for ConstructorListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = CONSTRUCTOR_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_constructor(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at_ts(CONSTRUCTOR_END_SET) || is_at_deriving(p)
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_DECL, CONSTRUCTOR_RECOVERY_SET),
            expected_constructor,
        )
    }

    fn allow_empty(&self) -> bool {
        false
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![|]
    }
}

/// Parses one constructor: a visibility, a name, and the fields it declares, if any.
///
/// A constructor is as visible as its data type unless it is marked `private`, which makes
/// it invisible outside the module that declares it.
fn parse_constructor(p: &mut MlkParser) -> ParsedSyntax {
    if !(p.at(IDENT) || p.at(T![private])) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.eat(T![private]);
    parse_name(p).or_add_diagnostic(p, expected_name);
    parse_adt_fields(p).ok();

    Present(m.complete(p, CONSTRUCTOR))
}

/// Parses the parameters of a function declaration, parentheses included.
// test mlk parameters_are_annotated_with_types
// fun applied(value: Map[Int, String], other: Int): Unit =
//     value
fn parse_parameters(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['(']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['(']);
    ParameterListParse.parse_list(p);
    p.expect(T![')']);

    Present(m.complete(p, PARAMETERS))
}

/// The parameters of a function declaration.
///
/// The list may be empty: a function that takes no arguments is written `fun f()`, not
/// `fun f`.
struct ParameterListParse;

impl ParseSeparatedList for ParameterListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = PARAMETER_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_parameter(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![')'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_PARAMETER, PARAMETER_RECOVERY_SET),
            expected_parameter,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }
}

/// Parses a single parameter: the pattern it binds, and the type it takes if it is written.
///
/// A parameter is a pattern rather than a name: a function that ignores an argument writes
/// the wildcard where a function that uses it writes a name, and the type is what a caller
/// reads either way.
// test mlk parameters_are_patterns_with_types
// fun ignored(_: Int, value: Int): Int =
//     value
fn parse_parameter(p: &mut MlkParser) -> ParsedSyntax {
    let pat = parse_pat_or_recover(p);

    if pat.is_absent() {
        return ParsedSyntax::Absent;
    }

    let m = pat.precede(p);

    parse_type_annotation(p).ok();

    Present(m.complete(p, PARAMETER))
}

/// Parses the type a parameter takes.
pub(crate) fn parse_type_annotation(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![:]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![:]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, TYPE_ANNOTATION))
}

/// Parses the type a function returns.
fn parse_fun_return_type_annotation(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![:]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![:]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, FUN_RETURN_TYPE_ANNOTATION))
}

/// Parses the body of a function declaration.
fn parse_fun_body(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![=]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![=]);
    parse_expr(p).or_add_diagnostic(p, expected_expr);

    Present(m.complete(p, FUN_BODY))
}
