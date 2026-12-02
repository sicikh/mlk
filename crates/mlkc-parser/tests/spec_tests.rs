//! The spec tests of the parser.
//!
//! Every fixture under [`spec_test::SPECS_DIR`] has a test of its own, declared below, and
//! a snapshot next to it that holds the parse. The test names are the ones the review sees
//! when a fixture changes, so they are spelled out instead of derived from the file names.
//!
//! A new fixture needs a line here: the tests read the directory of the fixtures as well,
//! and fail when a fixture it holds has no test.
//!
//! The specs written next to the rules run as well, and need no declaration of any kind:
//! see [`inline_specs`].

mod spec_test;

use std::path::PathBuf;

/// Declares a test per fixture, and the list of the fixtures they cover.
macro_rules! spec_tests {
    ($($name:ident: $fixture:literal,)*) => {
        $(
            #[test]
            fn $name() {
                spec_test::run($fixture);
            }
        )*

        /// The fixtures the tests of this file cover.
        const FIXTURES: &[&str] = &[$($fixture,)*];
    };
}

spec_tests! {
    // The program the language is being built for: the declarations of a prelude, and a
    // function that binds a name and calls another one.
    hello: "valid/hello.mlk",

    // Where every operator sits in the precedence table, and what parentheses, calls and the
    // signs in front of an expression do to it.
    expressions: "valid/expressions.mlk",

    // Bindings: nested, ignored, and bound to the result of a call.
    let_in: "valid/let_in.mlk",

    // Names: a prime after the first character is a character of a name, wherever a digit
    // may stand, and a name does not begin with one.
    primed_names: "valid/primed-names.mlk",

    // Names: the letters of any alphabet are characters of a name, and the dash rule reads
    // the same alphabet.
    unicode_names: "valid/unicode-names.mlk",

    // Paths of types, qualified and applied to type arguments, and paths of values, which
    // are written the same way.
    paths: "valid/paths.mlk",

    // Types left to be inferred, in a return type, a parameter and a type argument.
    infer_type: "valid/infer_type.mlk",

    // A module without items: the comment it holds belongs to the end of the file.
    comments: "valid/comments.mlk",

    // Strings: what a backslash escapes is part of the literal, and the literal ends at the
    // quote that is not escaped.
    strings: "valid/strings.mlk",

    // A path rooted at the project, in the preamble, in an import, in a type and in an
    // expression.
    project_paths: "valid/project_paths.mlk",

    // An import of a tree: the names a path brings in, the name each is brought in under, and
    // the keyword `self` for the path itself.
    import_trees: "valid/import_trees.mlk",

    // What a value may be followed by: a call, a call with the value passed as the first
    // argument, a field read, and a chain of them.
    chains: "valid/chains.mlk",

    // The pipeline: a value, the call it goes into, and a place among the arguments of that
    // call for the value. What is written after a step is written after the pipeline, and the
    // step is one call.
    pipelines: "valid/pipelines.mlk",

    // A choice between expressions: a condition, the expression it selects, the arms written
    // after it, and the expression selected when no condition holds. Every part is an
    // expression, and what follows one of them ends it.
    if_expr: "valid/if.mlk",

    // A lambda: a function written where a value belongs, with the patterns it binds, the body
    // it computes, and what the body extends to.
    lambdas: "valid/lambdas.mlk",

    // A `local`: the items of a module written where a value belongs, and the expression their
    // names are visible in. Each item is read as the item of a module it is, and the list is
    // a list of them.
    local: "valid/local.mlk",

    // A `let` without its `in`: the binding expression is parsed and the diagnostic points
    // at the place where the body was supposed to start.
    missing_in: "invalid/missing_in.mlk",

    // A token that stands where a declaration belongs: it is kept as a bogus declaration,
    // and the declarations around it are parsed as if it were not there.
    stray_token: "invalid/stray_token.mlk",

    // A character the language does not have: the lexer reports it, and the parser
    // recovers from the token it became.
    lexical_error: "invalid/lexical_error.mlk",

    // A parameter that does not start with a name.
    broken_parameter: "invalid/broken_parameter.mlk",

    // A call that is never closed.
    unclosed_call: "invalid/unclosed_call.mlk",

    // `project` written where a name belongs: the keyword is a root, and a root is what a path
    // starts at. The path keeps the segments around it, and the `let` around the mistake is
    // read whole.
    project_not_a_root: "invalid/project_not_a_root.mlk",

    // An arrow that is not followed by a call: a step is a callee and an argument list, and
    // what is written of it around the mistake is kept.
    arrow_without_a_call: "invalid/arrow_without_a_call.mlk",

    // A dot that is not followed by a field name: the name after the dot belongs to the value
    // before it, and the field read around the mistake is kept.
    field_without_a_name: "invalid/field_without_a_name.mlk",

    // What is wrong with a pipeline as syntax: a step that writes no place for the value,
    // a right side that is not a call, and a `_` written where no pipeline passes a value.
    broken_pipelines: "invalid/pipelines.mlk",

    // The keyword written where a name belongs all over a module: the preamble, the items and
    // the `in` of a `let` are read whole around it.
    project_written_as_a_name: "invalid/project_written_as_a_name.mlk",

    // The keyword written where a pattern belongs: the type of the parameter and the value and
    // the `in` of the `let` are read whole around it.
    project_where_a_pattern_belongs: "invalid/project_where_a_pattern_belongs.mlk",

    // An `if` with a part of it missing: the condition, the `then` of the first branch, and the
    // condition and the expression of an `elif` are what the parser reports, and the declaration
    // after the broken expression is read as the declaration it is.
    if_missing_parts: "invalid/if.mlk",

    // What is wrong with a lambda as syntax: a parameter that is not a pattern, the arrow and the
    // body that are not written, and a parameter list that is never closed.
    broken_lambdas: "invalid/lambdas.mlk",

    // What is wrong with a `local` as syntax: an item that is not a declaration, an item whose
    // body the parser could not read, and the `in` that ends the list that is not written.
    broken_local: "invalid/local.mlk",

    // What is wrong with an import as syntax: a name a group is brought in under, and the
    // keyword `self` written outside the group it belongs to.
    broken_import_trees: "invalid/import_trees.mlk",

    // The four forms of a data declaration: the fields after the name, the constructors after
    // the `=`, the fields of a constructor, and the empty form. A field is named or positional,
    // a constructor with no fields is a bare name, and the bar before the first constructor is
    // optional. A data type declares the parameters it is applied to, and a constructor may be
    // private.
    data: "valid/data.mlk",

    // A match: the value it reads, the arms it tries in order, and the `end` that closes it.
    // An arm is a pattern and a body, the bar before the first arm is optional, and a match may
    // have no arms at all.
    match_expr: "valid/match.mlk",

    // What a data declaration rejects as syntax: a field list with no field, and a constructor
    // list with no constructor. The declaration after a broken one is read as the declaration
    // it is.
    broken_data: "invalid/data.mlk",

    // Function types: one type or a parenthesized list on the left of an arrow, the result on
    // the right, arrows that associate to the right, and parentheses that group a type.
    function_types: "valid/function_types.mlk",

    // What a function type rejects as syntax: a list of types in parentheses that no arrow
    // follows, and an arrow whose result is not written.
    broken_function_types: "invalid/function_types.mlk",

    // Classes, impls, the constraints they bind, the dictionaries a call supplies, and the
    // deriving clause of a data declaration.
    classes: "valid/classes.mlk",
}

/// A fixture without a test is a snapshot nobody looks at.
#[test]
fn every_fixture_has_a_test() {
    let mut covered: Vec<PathBuf> = FIXTURES
        .iter()
        .map(|fixture| spec_test::fixture_path(fixture))
        .collect();
    covered.sort();

    let fixtures = spec_test::fixtures();

    assert!(
        !fixtures.is_empty(),
        "no fixture was found under {}",
        spec_test::SPECS_DIR
    );

    assert_eq!(
        fixtures,
        covered,
        "the fixtures under {} and the tests of this file disagree",
        spec_test::SPECS_DIR
    );
}

/// The specs written next to the rules they cover.
///
/// A spec is a comment in the source of the parser, holding a module that must parse
/// cleanly:
///
/// ```text
/// // test mlk let_in
/// // fun main(): Int =
/// //     let x = 1 in
/// //     x
/// ```
///
/// The comment sits where the rule it covers lives, so that the rule and the module it is
/// expected to parse are read together. A mistake is described by a fixture under `specs`,
/// whose snapshot holds the diagnostics and the tree the parser recovered into.
#[test]
fn inline_specs() {
    spec_test::run_inline_specs();
}
