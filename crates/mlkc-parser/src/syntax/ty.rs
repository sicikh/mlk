//! Types, and the paths they are written with.
//!
//! A path is written the same way wherever it is written: what a type is named by and what a
//! value is named by are one rule of the grammar, and an expression reads it by the same
//! [`parse_path`]. What a path means is what differs, and that is the business of whoever
//! reads the tree.

use mlkc_parser_core::{
    parse_lists::ParseSeparatedList,
    parse_recovery::{ParseRecoveryTokenSet, RecoveryResult},
    parsed_syntax::ParsedSyntax::Present,
    prelude::*,
};
use mlkc_syntax::{
    SyntaxKind::{
        self, ARROW_PARAMETER, ARROW_TYPE, BOGUS_TYPE, IMPL_TYPE, INFER_TYPE, PAREN_TYPE, PATH,
        PATH_QUALIFIER, PATH_SEGMENT, PATH_TYPE, PROJECT, TUPLE_TYPE, TYPE_ARG_LIST, TYPE_ARGS,
        TYPE_LAMBDA, TYPE_LIST, UNDERSCORE,
    },
    T,
};

use crate::{
    parser::MlkParser,
    syntax::{
        auxiliary::parse_name,
        parse_error::{
            expected_arrow_after_a_type_list, expected_name, expected_type,
            expected_type_parameter, project_where_a_name_belongs, self_where_a_name_belongs,
        },
    },
};

/// The tokens a broken type is recovered at: the end of the list of types it is a part of,
/// the end of the annotation it was written in, and the arrow of the function type it is the
/// parameter of.
const TYPE_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T![']'], T![=], T![')'], T![->]];

/// Parses a type.
//
// A type is a path, the type of a value to infer, a function type, or a type in parentheses
// that groups it. An arrow is right-associative: `a -> b -> c` is a function that gives back
// a function, which is what [`parse_type`] reads by parsing the result as a type of its own.
// test mlk a_type_may_be_left_to_be_inferred
// fun inferred(value: _): _ =
//     value
//
// test mlk a_parameter_may_hide_the_type_it_implements
// fun consume(iter: impl Iterator[Int]): Unit =
//     Unit
//
// test mlk a_type_may_be_a_function
// fun applied(f: Int -> String): String =
//     f(1)
//
// test mlk a_function_type_may_take_several_parameters
// fun applied(f: (Int, String) -> Bool): Bool =
//     f(1, "text")
//
// test mlk arrows_associate_to_the_right
// fun curried(f: Int -> String -> Bool): Bool =
//     f(1)("text")
//
// test mlk a_type_in_parentheses_groups
// fun higher-order(f: (Int -> String) -> Bool): Bool =
//     f(g)
//
// test mlk a_type_may_be_a_type_lambda
// fun abstract(value: fn[t : Type] => Int): Int =
//     value
//
// test mlk a_type_lambda_may_bind_several_parameters
// fun abstract(value: fn[t, u : Type] => Int): Int =
//     value
pub(crate) fn parse_type(p: &mut MlkParser) -> ParsedSyntax {
    if p.at(T![fn]) {
        return parse_type_lambda(p);
    }

    if p.at(T![impl]) {
        return parse_impl_type(p);
    }

    if p.at(T!['(']) {
        return parse_parenthesized_or_arrow_type(p);
    }

    let lhs = match p.cur() {
        UNDERSCORE => parse_infer_type(p),
        _ => parse_path(p).map(|path| path.precede(p).complete(p, PATH_TYPE)),
    };

    if lhs.is_absent() || !p.at(T![->]) {
        return lhs;
    }

    let parameter = lhs.unwrap().precede(p).complete(p, ARROW_PARAMETER);
    let arrow = parameter.precede(p);

    p.bump(T![->]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(arrow.complete(p, ARROW_TYPE))
}

/// Parses the type an `impl` binds: `impl Iterator[Int]` ([ADR-0036]).
///
/// What follows the keyword is a type, and the lowering reads it as the class application the
/// parameter hides; whether the keyword stands where the language allows it is the lowering's
/// question, not this rule's.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn parse_impl_type(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![impl]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![impl]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, IMPL_TYPE))
}

/// Parses a type-level function: `fn[t : Kind] => T`.
///
/// The `fn` of a type is what tells a type lambda from the lambda of a value: the two are
/// written the same way, and what follows says which is which ([ADR-0034]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
fn parse_type_lambda(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![fn]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![fn]);
    crate::syntax::module::parse_type_parameters(p).or_add_diagnostic(p, expected_type_parameter);
    p.expect(T![=>]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, TYPE_LAMBDA))
}

/// Parses a type in parentheses, and the function type whose parameters the parentheses are.
///
/// The list between the parentheses is read first, and the arrow after it is what says which
/// of the two the parentheses are: a list of parameters when it follows, and a grouped type
/// when it does not. A grouped type holds exactly one type; a list of any other length is
/// a mistake, and what it is the parameters of is the arrow that is not there.
fn parse_parenthesized_or_arrow_type(p: &mut MlkParser) -> ParsedSyntax {
    let m = p.start();

    p.bump(T!['(']);
    let mut list = TypeListParse { count: 0 };
    list.parse_list(p);
    p.expect(T![')']);

    if p.at(T![->]) {
        let tuple = m.complete(p, TUPLE_TYPE);
        let arrow = tuple.precede(p);

        p.bump(T![->]);
        parse_type(p).or_add_diagnostic(p, expected_type);

        return Present(arrow.complete(p, ARROW_TYPE));
    }

    let paren = m.complete(p, PAREN_TYPE);

    if list.count != 1 {
        p.error(expected_arrow_after_a_type_list(p, p.cur_range()));
    }

    Present(paren)
}

/// The types of a parenthesized list: the parameters of a function type, or the one type
/// a pair of parentheses groups.
struct TypeListParse {
    /// How many types the list holds, which is what decides whether the parentheses group
    /// a type or are the parameters of a function that takes several.
    count: usize,
}

impl ParseSeparatedList for TypeListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = TYPE_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        self.count += 1;

        parse_type(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![')'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_TYPE, TYPE_RECOVERY_SET),
            expected_type,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// Parses the type of a value the reader is meant to infer: `_`.
fn parse_infer_type(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!["_"]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!["_"]);

    Present(m.complete(p, INFER_TYPE))
}

/// Parses a path: a single segment, or a segment qualified by another path, as in `a::b::c`.
///
/// A qualified path is a path whose qualifier is a path of its own, and the qualifier is
/// what holds the `::`: `a::b` is a path of the segment `b` qualified by `a::`. Every `::`
/// therefore closes the path parsed so far into a qualifier, and starts a path around it.
///
/// The first segment of a path is its root, and it is the only one that may be written as the
/// project the module is in: `project::types` is a path of the name `types` inside this project,
/// and a keyword after a `::` is not a root.
//
// A path is what a type is written as and what an expression names a value by, so the rule
// is read from both sides of the grammar and lives apart from either.
// test mlk a_path_qualifies_its_segments
// fun qualified(value: std::core::Int): Unit =
//     value
//
// test mlk a_path_may_be_rooted_at_the_project
// fun rooted(): Int =
//     project::types::start-app(1)
pub(crate) fn parse_path(p: &mut MlkParser) -> ParsedSyntax {
    parse_path_with(p, true, false)
}

/// Parses the path an import is written as, up to the `::` that opens the names taken from it.
///
/// An import reads its names from a path, and the `::` that opens a group is not a qualifier:
/// `std::core::{Map}` is the path `std::core` and a group, so the path ends where the group
/// begins, and the `::` is the group's own.
///
/// `root` says whether the path may be rooted at the project keyword, which is what the path
/// an import begins with may be: a path written inside a group is read inside the path before
/// it, and the keyword there is a mistake the segment parser reports.
pub(crate) fn parse_use_path(p: &mut MlkParser, root: bool) -> ParsedSyntax {
    parse_path_with(p, root, true)
}

/// Parses a path, with the two things a caller may have a say about: whether its first
/// segment may be the project keyword, and whether it ends where a group of an import begins.
fn parse_path_with(p: &mut MlkParser, root: bool, until_group: bool) -> ParsedSyntax {
    let segment = parse_path_segment(p, root);

    if segment.is_absent() {
        return ParsedSyntax::Absent;
    }

    // A single segment is a path already.
    let mut path = segment.map(|segment| segment.precede(p).complete(p, PATH));

    while p.at(T![::]) && !(until_group && p.nth_at(1, T!['{'])) {
        let qualifier = path.precede(p);

        p.bump(T![::]);
        let qualifier = qualifier.complete(p, PATH_QUALIFIER);

        // The segment that follows the `::` is the segment of the new path, not a child of
        // the qualifier: the qualifier is closed before it is parsed.
        let m = qualifier.precede(p);
        let segment = parse_path_segment(p, false);

        // `self` is a keyword of the imports, and what it names is the path the group it is
        // written in takes names from: written after a `::`, it is a name a path cannot hold,
        // and the reader is told where it belongs.
        if until_group && segment.is_absent() && p.at(T![self]) {
            let diagnostic = self_where_a_name_belongs(p, p.cur_range());
            p.error(diagnostic);
        } else {
            segment.or_add_diagnostic(p, expected_name);
        }

        path = Present(m.complete(p, PATH));
    }

    path
}

/// Parses a segment of a path: where it starts, and the type arguments applied to it.
///
/// A segment that a path is rooted at may be the project keyword, which is what `root` says:
/// only the first segment of a path is read that way, and the segments after it are names. A
/// keyword written after a `::` is a mistake a reader is told about, and it is read as the
/// segment it is written as all the same: what a mistake in a path costs is the segment, and
/// not the path it is written in.
fn parse_path_segment(p: &mut MlkParser, root: bool) -> ParsedSyntax {
    let segment = if p.at(T![project]) {
        if !root {
            let diagnostic = project_where_a_name_belongs(p, p.cur_range());
            p.error(diagnostic);
        }

        parse_project(p)
    } else {
        parse_name(p)
    };

    if segment.is_absent() {
        return ParsedSyntax::Absent;
    }

    let m = segment.precede(p);

    parse_type_args(p).ok();

    Present(m.complete(p, PATH_SEGMENT))
}

/// Parses the project the module is written in: the keyword a path is rooted at.
fn parse_project(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![project]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![project]);

    Present(m.complete(p, PROJECT))
}

/// Parses the type arguments of a path segment.
// test mlk type_arguments_are_applied_to_a_segment
// fun applied(value: Map[Int, String,]): Unit =
//     value
//
// test mlk type_arguments_nest
// fun nested(value: Map[Int, Map[String, Int]]): Unit =
//     value
pub(crate) fn parse_type_args(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['[']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['[']);
    TypeArgListParse.parse_list(p);
    p.expect(T![']']);

    Present(m.complete(p, TYPE_ARGS))
}

/// The list of the type arguments of a path segment: `Map[Int, String]`.
struct TypeArgListParse;

impl ParseSeparatedList for TypeArgListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = TYPE_ARG_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_type(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![']'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_TYPE, TYPE_RECOVERY_SET),
            expected_type,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}
