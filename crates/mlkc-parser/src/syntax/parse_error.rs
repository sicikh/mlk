//! The diagnostics the parse rules report.
//!
//! A rule never builds a diagnostic inline: it asks one of these for what it expected, so
//! that the same mistake is described the same way everywhere, and so that the message can
//! depend on what the parser found (the token, or the end of the file).

use mlkc_parser_core::{Parser, diagnostic::ParseDiagnostic};
use mlkc_rowan::{TextLen, TextRange};

use crate::parser::MlkParser;

/// The parser expected a declaration: `fun`, `data`, an attribute list in front of one of
/// them, or `pub`.
pub(crate) fn expected_declaration(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("declaration", range, p)
}

/// The parser expected a name, which is what `fun`, `data`, an attribute, a field, and a path
/// segment need.
pub(crate) fn expected_name(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("name", range, p)
}

/// The parser found the project keyword where a name of a path belongs.
///
/// A path is rooted at the project --- `project::core` --- and the segment it starts at is the
/// only one that is written that way: after a `::`, a name belongs. The keyword is read as the
/// segment it is written as all the same, so that a path a mistake is written in stays whole.
pub(crate) fn project_where_a_name_belongs(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        format!(
            "Expected a name but instead found '{}': the keyword `project` roots a path, and a \
         name belongs after a `::`.",
            p.text(range)
        ),
        range,
    )
}

/// The parser found the keyword `self` where a name of an import belongs.
///
/// What `self` names is the path the group it is written in takes names from, so it is written
/// among the names of that group: `use std::prelude::{self}` takes `std::prelude` itself, and
/// the keyword is a name of no path.
pub(crate) fn self_where_a_name_belongs(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        format!(
            "Expected a name but instead found '{}': what `self` names is the path the group it \
         is written in takes names from, and it is written inside the group, as in \
         `use std::prelude::{{self}}`.",
            p.text(range)
        ),
        range,
    )
}

/// The parser expected a name an import takes from a path, or the keyword `self` for the path
/// itself.
pub(crate) fn expected_import_name(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    let expected = "a name or `self`";

    let message = if p.source().text().text_len() <= range.start() {
        format!("Expected {expected} but instead found the end of the file.")
    } else {
        format!("Expected {expected} but instead found '{}'.", p.text(range))
    };

    ParseDiagnostic::new(message, range)
}

/// The parser found the name an import tree is brought in under written after the names a
/// group takes from a path.
///
/// What is brought in under a name is one name, and a group is where several are written at
/// once: `use a::{b} as c` renames nothing, and what a reader writes is `use a::{b as c}`.
pub(crate) fn alias_after_a_group(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        format!(
            "Expected the end of the import but instead found '{}': what is brought in under a \
         name is one name, and the names a group takes are renamed where each is written, as \
         in `use a::{{b as c}}`.",
            p.text(range)
        ),
        range,
    )
}

/// The parser expected the parameter list of a function declaration.
pub(crate) fn expected_parameters(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("parameter list", range, p)
}

/// The parser expected a parameter of a function declaration.
pub(crate) fn expected_parameter(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("parameter", range, p)
}

/// The parser expected an expression.
pub(crate) fn expected_expr(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("expression", range, p)
}

/// The parser expected a parameter of a data type.
pub(crate) fn expected_type_parameter(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("type parameter", range, p)
}

/// The parser expected a member of a class: an associated type, a method, or the `required`
/// formula.
pub(crate) fn expected_class_member(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("class member", range, p)
}

/// The parser expected a member of an impl: a method with its body or an associated-type
/// equation.
pub(crate) fn expected_impl_member(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("impl member", range, p)
}

/// The parser expected a constraint: a binder for a class application, or an equation
/// ascribing an associated type.
pub(crate) fn expected_constraint(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("constraint", range, p)
}

/// The parser expected a dictionary: an entry, or an entry filling a named binder.
pub(crate) fn expected_dictionary_entry(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("dictionary", range, p)
}

/// The parser expected a derived impl: `['private'] name : Class[args]`.
pub(crate) fn expected_derive_entry(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("derive entry", range, p)
}

/// The parser expected a field of a data declaration.
pub(crate) fn expected_field(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("field", range, p)
}

/// The parser expected a constructor of a data declaration.
pub(crate) fn expected_constructor(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("constructor", range, p)
}

/// The parser found the keyword `project` where a pattern belongs.
///
/// The keyword roots a path --- `project::types::Thing` --- and a pattern is a name, a
/// literal, or a constructor path: a bare `project` names nothing a value is matched against
/// or bound by.
pub(crate) fn project_where_a_pattern_belongs(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        format!(
            "Expected a pattern but instead found '{}': the keyword `project` roots a path, and \
             a pattern is a name, a literal, or a constructor path.",
            p.text(range)
        ),
        range,
    )
}

/// The parser expected the arrow of a function type after a list of types in parentheses.
///
/// Parentheses around several types, or around none, are the parameters of a function type,
/// and what makes them a type is the arrow after them. A pair of parentheses that groups one
/// type needs no arrow.
pub(crate) fn expected_arrow_after_a_type_list(
    _p: &MlkParser,
    range: TextRange,
) -> ParseDiagnostic {
    ParseDiagnostic::new(
        "Expected `->` after the types in parentheses: a list of types is the parameters of \
         a function type, and a type in parentheses that groups one type holds exactly one.",
        range,
    )
}

/// The parser expected a type.
pub(crate) fn expected_type(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("type", range, p)
}

/// The parser expected a path, which is what a preamble, a type, and the callee of a call
/// written with an arrow are written with.
pub(crate) fn expected_path(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("path", range, p)
}

/// The parser expected the callee of the call an arrow makes, and the arrow is what it
/// reports on.
///
/// The callee is what stands after the arrow, and the token that stands where it belongs is
/// very often the next declaration --- a body that ends with `value->` is followed by the `fun`
/// of the one after it --- so what is said is that the arrow has no callee, rather than that
/// the token a reader would be pointed at is one the path cannot be made of.
pub(crate) fn expected_path_after_the_arrow(range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        "Expected a path after the `->`: an arrow is written with the call it makes.",
        range,
    )
}

/// The parser expected a pattern, which is what the left-hand side of `let` is.
pub(crate) fn expected_pattern(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new_single_node("pattern", range, p)
}

/// The parser expected the call a step is, and found what is not one.
///
/// What stands on the right of a `|>` is a step: a call, with a `_` among its arguments for
/// the value the pipeline passes. A value, a sign, a parenthesis --- anything that is not
/// a call --- has nowhere to put the value, and the tokens are read as a step that is not
/// there rather than as a step of something else.
///
/// The message quotes no piece of the text, because what it is reported at is not always a piece
/// of a step: where the tokens are not one, the `|>` is what the reader is pointed at.
pub(crate) fn expected_call_after_a_pipe(range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        "Expected a call after the `|>`: a step is a call, and a `_` among its arguments is \
         where the value the pipeline passes goes.",
        range,
    )
}

/// The parser expected a place for the value a pipeline passes, and the call it read writes
/// none.
///
/// A step that writes no `_` is a call the value cannot reach, and the call is what the reader
/// is told about: `x |> f(a)` is a step only as `x |> f(a, _)`.
pub(crate) fn expected_place(range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        "Expected a `_` among the arguments: a step passes the value the pipeline gives it \
         into the call it is, and a `_` is where that value goes.",
        range,
    )
}

/// The parser found a `_` where no pipeline passes a value.
///
/// A `_` is a place for the value a pipeline passes, and it is read only among the arguments
/// of the call on the right of a `|>`: anywhere else it is not a value, and what stands where
/// one belongs is read as an expression that is not there.
pub(crate) fn place_outside_a_step(p: &MlkParser, range: TextRange) -> ParseDiagnostic {
    ParseDiagnostic::new(
        format!(
            "Expected a value but instead found '{}': a `_` is the place a pipeline passes its \
             value into, and it is written among the arguments of the call on the right of \
             a `|>`.",
            p.text(range)
        ),
        range,
    )
}
