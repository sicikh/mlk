//! A path as a module wrote it: where it starts, and the names it is made of.

use mlkc_hir_def::{
    ItemTree, Name, PathAnchor, PathData, PathRoot, PlainPath, TypeRef, path::PathSegmentData,
};
use mlkc_rowan::{AstNode, AstSeparatedList};
use mlkc_syntax::{
    Path, PathRoot as PathRootSyntax, PathSegment, PathType, SyntaxNode, Type as TypeSyntax,
    TypeArgs, TypeLambda,
};
use mlkc_vfs::FileId;

use crate::{LoweringDiag, LoweringError, syntax, ty};

/// A name a type is written with at the root of a path, and where it is written.
///
/// A name written where a type belongs is a name of the module --- an entity of it, or an
/// import of it --- or the name of a project the module may name, and what a name is is not
/// something the type says: what a caller does with one is check it against the module and the
/// projects it may name once the module is whole ([`crate::item`]).
#[derive(Debug, Clone)]
pub(crate) struct WrittenName {
    /// The name the path is rooted at.
    pub(crate) name: Name,
    /// The name as the module wrote it, which is where a diagnostic points.
    pub(crate) node: SyntaxNode,
}

/// Collects the names the types written under `node` are rooted at, each with where it is
/// written.
///
/// A type is a tree of paths --- what a path applies an argument to is a type of its own --- and
/// a path is rooted at a name or at the project keyword: what is collected is the root of every
/// path of every type under `node`, in the order the paths are written.
pub(crate) fn written_names(node: &SyntaxNode, bound: &[Name], names: &mut Vec<WrittenName>) {
    for node in node.descendants() {
        let Some(path_type) = PathType::cast(node) else {
            continue;
        };

        // A path the parser could not read is a type that is missing: it is no name at all, and
        // the parse is what reported it.
        let Ok(path) = path_type.path() else {
            continue;
        };

        let Some(name) = root_name(&path) else {
            continue;
        };

        // A name the declaration binds as a type parameter is a type variable, not a name of
        // the module ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        if bound.contains(&name.name) {
            continue;
        }

        // A name a type lambda of the type encloses is a binder, and a path rooted at it names
        // the binder rather than the module ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        if path_type
            .syntax()
            .ancestors()
            .filter_map(TypeLambda::cast)
            .any(|lambda| binds(&lambda, &name.name))
        {
            continue;
        }

        names.push(name);
    }
}

/// Whether a type lambda binds `name`.
fn binds(lambda: &TypeLambda, name: &Name) -> bool {
    lambda.parameters().is_ok_and(|parameters| {
        parameters
            .parameters()
            .iter()
            .filter_map(|parameter| parameter.ok())
            .any(|parameter| syntax::name(parameter.name()) == *name)
    })
}

/// The name a path is rooted at, if it is rooted at one.
///
/// A path rooted at the project keyword is rooted at no name: what it names is the project the
/// module is written in, which no module decides.
pub(crate) fn root_name(path: &Path) -> Option<WrittenName> {
    let name = match first_segment(path)?.root().ok()? {
        PathRootSyntax::Name(name) => name,
        PathRootSyntax::Project(_) => return None,
    };

    Some(WrittenName {
        name: syntax::name_of(&name),
        node: name.syntax().clone(),
    })
}

/// Whether a module may write `name` at the root of a path.
///
/// A name a path may be rooted at is a name of the module --- an entity of it, or an import of
/// it --- or the name of a project the module may name. A name that is neither is a name nothing
/// resolves, and the module alone decides it: the module is where a reader is told about it
/// ([ADR-0004]).
///
/// [adr-0004]: ../../docs/adr/0004-module-system.md
pub(crate) fn names_a_name(tree: &ItemTree, name: &Name) -> bool {
    if tree.scope().get(name).is_some_and(|entry| !entry.is_none()) {
        return true;
    }

    tree.scope().project_named(name).is_some()
}

/// The names a module writes that neither the module nor a project holds, reported where each of
/// them is written.
///
/// A name written where a type belongs is a name of the module --- an entity of it, or an import
/// of it --- or the name of a project the module may name. A name that is neither is a name that
/// resolves to nothing wherever it is read, and the module alone decides it: the module is where
/// a reader is told about it ([ADR-0004]).
///
/// [adr-0004]: ../../docs/adr/0004-module-system.md
pub(crate) fn unresolved(
    names: &[WrittenName],
    tree: &ItemTree,
    file: FileId,
) -> Vec<LoweringDiag> {
    names
        .iter()
        .filter(|written| !names_a_name(tree, &written.name))
        .map(|written| {
            let error = LoweringError::UnresolvedName {
                name: written.name.clone(),
            };

            LoweringDiag::new(error, syntax::span(file, &written.node))
        })
        .collect()
}

/// A path as it was written, with no resolution of its root.
///
/// What the root of a path denotes is decided by the caller that knows more than the syntax
/// does: a body anchors a path to the binding it names, and the item tree's builder anchors
/// what is left against the names the module declares and the projects it may name. A path that
/// neither of them knows stays [`PathAnchor::Unresolved`]. The one root the syntax decides is
/// the keyword `project`, which names the project the module is written in --- what a module
/// knows of itself without a manifest --- and which no list of projects and no scope of the
/// module has a say about.
pub(crate) fn data(path: &Path, file: FileId, diagnostics: &mut Vec<LoweringDiag>) -> PathData {
    let root = root(path);
    let args = first_segment(path).and_then(|segment| segment.type_args());

    // A project is not a type: the keyword names the project the module is written in, and what
    // is applied to it is applied to nothing. What a root written as a name denotes is not
    // a module's to decide, and whether an argument belongs to it is what the stage that holds
    // the scopes reads.
    if matches!(root, PathRoot::Project)
        && let Some(args) = &args
    {
        let error = LoweringError::ProjectWithTypeArguments { path: plain(path) };
        let diagnostic = LoweringDiag::new(error, syntax::span(file, args.syntax()));

        diagnostics.push(diagnostic);
    }

    PathData {
        anchor: match root {
            PathRoot::Project => PathAnchor::Project(None),
            PathRoot::Named(_) => PathAnchor::Unresolved,
        },
        root,
        root_args: arguments(args, file, diagnostics),
        segments: names(path, file, diagnostics),
    }
}

/// A path as an interned plain path: where it starts, and the names it is made of, which is
/// what an import and the path a module declares itself as are written as.
///
/// A plain path carries no type arguments and no resolution: it is a path as a name of
/// something in the project, and what it names is what the stage that holds the scopes says.
pub(crate) fn plain(path: &Path) -> PlainPath {
    let mut segments = Vec::new();

    collect(path, &mut segments, &mut |segment| segment_name(segment));

    // The root is where the path starts, and a plain path holds it apart from the names: the
    // segments of the path are the root first, and the names of the plain path are what follows.
    PlainPath::from_root(root(path), segments.into_iter().skip(1))
}

/// The path a name of a group is read inside: the path written before the group, continued by
/// the path the name is written as.
///
/// What a node of an import tree names is read inside the path before it: what
/// `use std::{core::Int}` takes is the name `std::core::Int`. The names of the joined path are
/// therefore the names of the prefix, the name the node is rooted at, and the names after it.
/// The one thing a node is not read inside is the project keyword: it names the project itself,
/// which the parser reports where no path can hold it, and what such a node contributes is its
/// names.
pub(crate) fn appended(prefix: &PlainPath, path: &PlainPath) -> PlainPath {
    PlainPath::from_root(
        prefix.root().clone(),
        prefix
            .segments()
            .iter()
            .chain(path.root().name())
            .chain(path.segments())
            .cloned(),
    )
}

/// The type arguments written at a path, if it carries any.
///
/// A path that names something of the project is a path of names: an argument written at a
/// segment is what a type of the language is applied to, and it is the first such argument
/// that a caller reports.
pub(crate) fn type_args(path: &Path) -> Option<TypeArgs> {
    // The qualifier comes first, so the arguments of a path are read from its innermost
    // segment outwards, which is the order they are written in.
    if let Some(qualifier) = path.qualifier()
        && let Ok(prefix) = qualifier.path()
        && let Some(args) = type_args(&prefix)
    {
        return Some(args);
    }

    path.segment().ok().and_then(|segment| segment.type_args())
}

/// Where a path starts: the project the module is written in, or the name it starts at.
///
/// The root is the first segment of the path, and a path the parser could not read has none:
/// where such a path starts is a name that is not there.
fn root(path: &Path) -> PathRoot {
    match first_segment(path).and_then(|segment| segment.root().ok()) {
        Some(PathRootSyntax::Project(_)) => PathRoot::Project,
        Some(PathRootSyntax::Name(name)) => PathRoot::Named(syntax::name_of(&name)),
        None => PathRoot::Named(Name::missing()),
    }
}

/// The first segment of a path.
///
/// A path is written as a qualifier and a segment, one inside the other, so the first segment
/// of a path is the segment of its innermost qualifier.
fn first_segment(path: &Path) -> Option<PathSegment> {
    match path.qualifier().and_then(|qualifier| qualifier.path().ok()) {
        Some(prefix) => first_segment(&prefix),
        None => path.segment().ok(),
    }
}

/// The names of a path after its root, in the order they are written.
fn names(path: &Path, file: FileId, diagnostics: &mut Vec<LoweringDiag>) -> Vec<PathSegmentData> {
    segments(path, file, diagnostics)
        .into_iter()
        .skip(1)
        .collect()
}

/// The segments of a path, the root first.
///
/// A path is written as a qualifier and a segment, one inside the other, so the segments of
/// the whole path are the segments of its qualifier and then its own.
fn segments(
    path: &Path,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Vec<PathSegmentData> {
    let mut segments = Vec::new();

    collect(path, &mut segments, &mut |segment| {
        segment_data(segment, file, diagnostics)
    });

    segments
}

/// Collects the segments of a path, its qualifier first, as `read` makes of them.
fn collect<T>(path: &Path, segments: &mut Vec<T>, read: &mut impl FnMut(&PathSegment) -> T) {
    if let Some(qualifier) = path.qualifier()
        && let Ok(prefix) = qualifier.path()
    {
        collect(&prefix, segments, read);
    }

    if let Ok(segment) = path.segment() {
        segments.push(read(&segment));
    }
}

/// One segment of a path.
fn segment_data(
    segment: &PathSegment,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> PathSegmentData {
    PathSegmentData {
        name: segment_name(segment),
        args: arguments(segment.type_args(), file, diagnostics),
    }
}

/// The name a segment is written as, or a name that is not there.
///
/// A segment that is written as the project is a root rather than a name, and a path that is
/// rooted there has no name of its own: what is left to a caller is the keyword itself.
fn segment_name(segment: &PathSegment) -> Name {
    match segment.root().ok().as_ref() {
        Some(PathRootSyntax::Name(name)) => syntax::name_of(name),
        _ => Name::missing(),
    }
}

/// The type arguments written at a segment.
///
/// A segment a type is written at is what a generic type is applied to; the types a mistake
/// left out are not arguments of it.
fn arguments(
    args: Option<TypeArgs>,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Vec<TypeRef> {
    let Some(args) = args else {
        return Vec::new();
    };

    args.type_arg_list()
        .syntax()
        .children()
        .filter_map(TypeSyntax::cast)
        .map(|ty| ty::type_of(ty, file, diagnostics))
        .collect()
}
