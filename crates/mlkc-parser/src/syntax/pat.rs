//! Patterns: what a value is matched against and what a name is bound by.
//!
//! A pattern is written where a value is bound --- the left-hand side of a `let`, a parameter
//! of a function --- and where a value is matched --- the arm of a `match`. What a pattern
//! names is decided later: a path of one uppercase name is a constructor or a type pattern,
//! and a path of one lowercase name is a binding, which is the lexical case convention
//! ([`ADR-0035`]).
//!
//! [`ADR-0035`]: ../../docs/adr/0035-data-declarations-and-patterns.md

use mlkc_parser_core::{
    parse_lists::ParseSeparatedList,
    parse_recovery::{ParseRecoveryTokenSet, RecoveryResult},
    parsed_syntax::ParsedSyntax::{self, Present},
    prelude::*,
};
use mlkc_syntax::{
    SyntaxKind::{
        self, BOGUS_PAT, CONSTRUCTOR_PAT, FALSE_KW, IDENT, INT_LITERAL, L_PAREN, LITERAL_PAT,
        NAMED_PATTERN_ARGUMENT, PAREN_PAT, PATH_PAT, PATTERN_ARGUMENT_LIST, PROJECT_KW,
        STRING_LITERAL, TRUE_KW, UNDERSCORE, WILDCARD_PAT,
    },
    T,
};

use crate::{
    parser::MlkParser,
    syntax::{
        auxiliary::parse_name,
        expr::{parse_bool_literal, parse_literal},
        parse_error::{expected_pattern, project_where_a_pattern_belongs},
        ty::parse_path,
    },
};

/// The tokens a broken pattern is recovered at: what follows a pattern wherever one is
/// written --- the `=` and the `in` of a `let`, the type of a parameter, the end of a list,
/// the arrow of a match arm, and the bar that starts the arm after it.
const PATTERN_RECOVERY_SET: TokenSet<SyntaxKind> =
    token_set![T![=], T![in], T![:], T![,], T![')'], T![=>], T![|], T![end]];

/// Parses a pattern.
// test mlk a_binding_may_be_ignored
// fun ignored(): Int =
//     let _ = 1 in
//     2
//
// test mlk a_pattern_may_be_a_literal
// fun matched(value: Int): Int =
//     let 0 = value in
//     1
//
// test mlk a_pattern_may_be_a_constructor
// fun opened(value: Option[Int]): Int =
//     let Some(x) = value in
//     x
//
// test mlk a_constructor_pattern_may_name_its_fields
// fun measured(value: Shape): Int =
//     let Rect(width = w, height = _) = value in
//     w
//
// test mlk patterns_group
// fun grouped(value: Int): Int =
//     let (x) = value in
//     x
pub(crate) fn parse_pat(p: &mut MlkParser) -> ParsedSyntax {
    match p.cur() {
        UNDERSCORE => parse_wildcard_pat(p),
        INT_LITERAL | STRING_LITERAL | TRUE_KW | FALSE_KW => parse_literal_pat(p),
        L_PAREN => parse_paren_pat(p),
        IDENT | PROJECT_KW => parse_path_or_constructor_pat(p),
        _ => ParsedSyntax::Absent,
    }
}

/// Parses a pattern, or what is written where one belongs and is not one.
///
/// A pattern is what a name is bound by, and a keyword or a literal is not one: what is
/// written there is read into a pattern that is not there, so that what the mistake costs is
/// the pattern. The tokens that follow one --- the `=` of a `let`, the type of a parameter ---
/// belong to the declaration rather than to the pattern, and are left where they are.
pub(crate) fn parse_pat_or_recover(p: &mut MlkParser) -> ParsedSyntax {
    match parse_pat(p).or_recover_with_token_set(
        p,
        &ParseRecoveryTokenSet::new(BOGUS_PAT, PATTERN_RECOVERY_SET),
        expected_pattern,
    ) {
        Ok(pat) => Present(pat),
        Err(_) => ParsedSyntax::Absent,
    }
}

/// Parses a pattern that is a literal: `0`, `"text"`, `true`.
fn parse_literal_pat(p: &mut MlkParser) -> ParsedSyntax {
    let literal = if p.cur().is_literal() {
        parse_literal(p)
    } else {
        parse_bool_literal(p)
    };

    literal.map(|literal| literal.precede(p).complete(p, LITERAL_PAT))
}

/// Parses a pattern that ignores its value: `_`.
fn parse_wildcard_pat(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!["_"]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!["_"]);

    Present(m.complete(p, WILDCARD_PAT))
}

/// Parses a pattern in parentheses: `(x)`.
fn parse_paren_pat(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['(']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['(']);
    parse_pat_or_recover(p).or_add_diagnostic(p, expected_pattern);
    p.expect(T![')']);

    Present(m.complete(p, PAREN_PAT))
}

/// Parses a pattern written as a path, and the arguments of one written as a call.
///
/// A path with an argument list is a constructor pattern or a type pattern; a path alone is a
/// binding when its name is lowercase, and a nullary constructor or type pattern when it is
/// not. The parser does not decide which: it reads the shape, and the case of the name and
/// what the name resolves to are what the pattern is.
fn parse_path_or_constructor_pat(p: &mut MlkParser) -> ParsedSyntax {
    // The keyword roots a path, and a path of it alone is not a pattern: what it costs is the
    // pattern, and the path around the mistake is kept.
    if p.at(PROJECT_KW) && !p.nth_at(1, T![::]) {
        p.error(project_where_a_pattern_belongs(p, p.cur_range()));
    }

    let path = parse_path(p);

    if path.is_absent() {
        return ParsedSyntax::Absent;
    }

    if !p.at(T!['(']) {
        return Present(path.unwrap().precede(p).complete(p, PATH_PAT));
    }

    let m = path.unwrap().precede(p);

    p.bump(T!['(']);
    PatternArgumentListParse.parse_list(p);
    p.expect(T![')']);

    Present(m.complete(p, CONSTRUCTOR_PAT))
}

/// The arguments of a constructor pattern: `Cons(head, tail)` or `Cons(head = h, tail = t)`.
///
/// A call-shaped pattern is not empty: a nullary constructor is written as a bare path, and
/// `Ctor()` is a mistake rather than a second way to write it.
struct PatternArgumentListParse;

impl ParseSeparatedList for PatternArgumentListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = PATTERN_ARGUMENT_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_pattern_argument(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![')'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_PAT, PATTERN_RECOVERY_SET),
            expected_pattern,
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

/// Parses one argument of a constructor pattern: a pattern, or a field name and a pattern.
///
/// The `=` is what tells a named argument from a pattern: a pattern starts with a value, and
/// an `=` follows every name that gives one a label.
fn parse_pattern_argument(p: &mut MlkParser) -> ParsedSyntax {
    if p.at(IDENT) && p.nth_at(1, T![=]) {
        let m = p.start();

        parse_name(p).ok();
        p.bump(T![=]);
        parse_pat(p).or_add_diagnostic(p, expected_pattern);

        return Present(m.complete(p, NAMED_PATTERN_ARGUMENT));
    }

    parse_pat(p)
}
