//! What a pattern is written as.
//!
//! A pattern is lowered into the body it belongs to: a binding is a name, a literal is
//! a value, and a constructor pattern is a path and the patterns of its arguments. What a
//! binding is is a node of the body's arena, which is why the lowering of one lives in
//! [`BodyLowering`](crate::body), and what is read here is what a pattern says before it is
//! a node of a body.

use mlkc_hir_def::Name;
use mlkc_rowan::AstSeparatedList;
use mlkc_syntax::{Pat as PatSyntax, Path as PathSyntax, PatternArgument};

/// The name a path binds, if the path is one name.
///
/// A binding is written as a path of one lowercase or caseless name; a qualified path names
/// a constructor or a type pattern, and an uppercase name names a constructor or a type
/// pattern as well ([ADR-0035]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
pub(crate) fn binding_name(path: &PathSyntax) -> Option<Name> {
    if path.qualifier().is_some() {
        return None;
    }

    let segment = path.segment().ok()?;
    let root = segment.root().ok()?;
    let name = root.as_name()?;
    let name = crate::syntax::name_of(name);

    if !is_cased(&name) { Some(name) } else { None }
}

/// Whether a name begins with an uppercase letter.
///
/// A constructor begins with an uppercase letter and a binding does not; a name whose first
/// letter has no case is caseless, and a caseless name is a binding.
fn is_cased(name: &Name) -> bool {
    name.as_str().chars().next().is_some_and(char::is_uppercase)
}

/// The first name a pattern binds, if it binds one.
///
/// A parameter is a pattern, and a pattern that destructures may bind several names: what
/// a name of a parameter is read for --- a message about the parameter, a duplicate --- is
/// the first name the pattern binds, in the order the pattern is written.
pub(crate) fn name(pattern: &PatSyntax) -> Option<Name> {
    match pattern {
        PatSyntax::PathPat(path) => path.path().ok().and_then(|path| binding_name(&path)),
        PatSyntax::ConstructorPat(constructor) => {
            for argument in constructor.arguments().iter().filter_map(|arg| arg.ok()) {
                match argument {
                    PatternArgument::NamedPatternArgument(named) => {
                        if let Some(name) = named.pat().ok().and_then(|pat| name(&pat)) {
                            return Some(name);
                        }
                    },
                    PatternArgument::Pat(pat) => {
                        if let Some(name) = name(&pat) {
                            return Some(name);
                        }
                    },
                }
            }

            None
        },
        PatSyntax::ParenPat(paren) => paren.pat().ok().and_then(|pat| name(&pat)),
        PatSyntax::LiteralPat(_) | PatSyntax::WildcardPat(_) | PatSyntax::BogusPat(_) => None,
    }
}
