//! A pattern as a body wrote it.

use mlkc_hir_def::{Name, Pat};
use mlkc_syntax::{Pat as PatSyntax, Path as PathSyntax};

use crate::syntax;

/// A pattern as it is written.
pub(crate) fn pat(pattern: &PatSyntax) -> Pat {
    match pattern {
        // A pattern written as a path binds the name it is when the path is one name; a path
        // that is qualified or names something of a type is a constructor or a type pattern,
        // which the HIR learns in a later stage.
        PatSyntax::PathPat(path) => {
            path.path()
                .ok()
                .and_then(|path| binding_name(&path))
                .map_or(Pat::Missing, Pat::Bind)
        },
        PatSyntax::WildcardPat(_) => Pat::Wildcard,
        // A pattern in parentheses is the pattern it holds.
        PatSyntax::ParenPat(paren) => paren.pat().map_or(Pat::Missing, |inner| pat(&inner)),
        // A literal, a constructor, and a pattern the parser could not read bind nothing: a
        // reader of the HIR does not have to care how it broke.
        PatSyntax::LiteralPat(_) | PatSyntax::ConstructorPat(_) | PatSyntax::BogusPat(_) => {
            Pat::Missing
        },
    }
}

/// The name a path binds, if the path is one name.
fn binding_name(path: &PathSyntax) -> Option<Name> {
    if path.qualifier().is_some() {
        return None;
    }

    let segment = path.segment().ok()?;
    let root = segment.root().ok()?;
    let name = root.as_name()?;

    Some(syntax::name_of(name))
}

/// A pattern at a position that may hold none, or one the parser could not read.
pub(crate) fn at(pattern: Option<PatSyntax>) -> Pat {
    match pattern {
        Some(pattern) => pat(&pattern),
        None => Pat::Missing,
    }
}

/// The name a pattern binds, if it binds one.
///
/// A pattern that binds no name --- the wildcard, or one the parser could not read --- binds
/// nothing, and a name that is not there is not one a reader is told about either.
pub(crate) fn name(pattern: &PatSyntax) -> Option<Name> {
    match pat(pattern) {
        Pat::Bind(name) if !name.is_missing() => Some(name),
        Pat::Bind(_) | Pat::Wildcard | Pat::Missing => None,
    }
}

/// The names a pattern binds, in the order they are written.
///
/// A pattern that binds no name --- the wildcard, or one the parser could not read --- binds
/// nothing, and so does a name that is not there: a body cannot refer to it.
pub(crate) fn bindings(pat: &Pat) -> Vec<Name> {
    match pat {
        Pat::Bind(name) if !name.is_missing() => vec![name.clone()],
        Pat::Bind(_) | Pat::Wildcard | Pat::Missing => Vec::new(),
    }
}
