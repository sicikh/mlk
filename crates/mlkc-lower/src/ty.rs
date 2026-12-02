//! A type as a module wrote it.

use mlkc_hir_def::{Kind, Name, TypeParameterData, TypeRef};
use mlkc_rowan::{AstNode, AstSeparatedList};
use mlkc_syntax::{
    ArrowParameterList, ImplType, PathType, SyntaxNode, Type as TypeSyntax, TypeLambda,
    TypeParameters,
};
use mlkc_vfs::FileId;

use crate::{LoweringDiag, diagnostic::LoweringError, path, syntax};

/// A type at a position that may hold none, or one the parser could not read.
pub(crate) fn type_ref(
    ty: Option<TypeSyntax>,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> TypeRef {
    match ty {
        Some(ty) => type_of(ty, file, diagnostics),
        None => TypeRef::Missing,
    }
}

/// A type as it is written.
pub(crate) fn type_of(
    ty: TypeSyntax,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> TypeRef {
    match ty {
        TypeSyntax::PathType(path_type) => {
            // A path the parser could not read is a type that is missing: a path of no
            // segments names nothing, and inventing one would be a lie.
            let Ok(path) = path_type.path() else {
                return TypeRef::Missing;
            };

            TypeRef::Path(path::data(&path, file, diagnostics))
        },
        TypeSyntax::InferType(_) => TypeRef::Infer,
        TypeSyntax::ArrowType(arrow) => {
            let params = match arrow.parameters().ok() {
                Some(ArrowParameterList::ArrowParameter(parameter)) => {
                    vec![
                        parameter
                            .ty()
                            .map_or(TypeRef::Missing, |ty| type_of(ty, file, diagnostics)),
                    ]
                },
                Some(ArrowParameterList::TupleType(tuple)) => {
                    tuple
                        .items()
                        .iter()
                        .filter_map(|ty| ty.ok())
                        .map(|ty| type_of(ty, file, diagnostics))
                        .collect()
                },
                None => Vec::new(),
            };
            let ret = arrow
                .result()
                .map_or(TypeRef::Missing, |ty| type_of(ty, file, diagnostics));

            TypeRef::Fn {
                params,
                ret: Box::new(ret),
            }
        },
        // The parentheses of a grouped type hold one type; a list of another length is what
        // the parser reported, and a type it does not group is missing.
        TypeSyntax::ParenType(paren) => {
            let mut items = paren.items().iter().filter_map(|ty| ty.ok());

            match (items.next(), items.next()) {
                (Some(ty), None) => type_of(ty, file, diagnostics),
                _ => TypeRef::Missing,
            }
        },
        TypeSyntax::TypeLambda(lambda) => type_lambda(&lambda, file, diagnostics),
        TypeSyntax::ImplType(impl_type) => impl_type_of(&impl_type, file, diagnostics),
        TypeSyntax::BogusType(_) => TypeRef::Missing,
    }
}

/// The type an `impl` binds, as it is written: `impl Iterator[Int]` ([ADR-0036]).
///
/// Where the `impl` may stand is the lowering's to check: the type here is the class
/// application the keyword hides.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn impl_type_of(
    impl_type: &ImplType,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> TypeRef {
    let bound = impl_type
        .bound()
        .map_or(TypeRef::Missing, |ty| type_of(ty, file, diagnostics));

    TypeRef::Impl {
        ty: Box::new(bound),
    }
}

/// A type-level function, as it is written: `fn[t : Kind] => T`.
fn type_lambda(lambda: &TypeLambda, file: FileId, diagnostics: &mut Vec<LoweringDiag>) -> TypeRef {
    let parameters = parameters(lambda.parameters().ok(), file, diagnostics);
    let body = lambda
        .body()
        .map_or(TypeRef::Missing, |ty| type_of(ty, file, diagnostics));

    TypeRef::Lam {
        parameters,
        body: Box::new(body),
    }
}

/// The parameters a type lambda binds, in the order they are written.
pub(crate) fn parameters(
    parameters: Option<TypeParameters>,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Vec<TypeParameterData> {
    let Some(parameters) = parameters else {
        return Vec::new();
    };

    parameters
        .parameters()
        .iter()
        .filter_map(|parameter| parameter.ok())
        .map(|parameter| {
            let name = syntax::name(parameter.name());
            let kind = parameter
                .kind()
                .and_then(|annotation| annotation.kind().ok())
                .map_or(Kind::Type, |kind| kind_of(&kind, &name, file, diagnostics));

            TypeParameterData { name, kind }
        })
        .collect()
}

/// Reads the kind a parameter is declared with.
///
/// A kind is `Type`, a parenthesized kind, or an arrow between kinds: `Type -> Type` is the kind
/// of a type constructor, and an arrow associates to the right. Anything else is what a reader is
/// told about, and the kind it is read as is `Type` ([ADR-0034]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
pub(crate) fn kind_of(
    ty: &TypeSyntax,
    parameter: &Name,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Kind {
    match ty {
        TypeSyntax::PathType(path_type) => {
            if is_the_type_kind(path_type) {
                Kind::Type
            } else {
                not_a_kind(type_node(ty), parameter, file, diagnostics);
                Kind::Type
            }
        },
        TypeSyntax::ImplType(_) => {
            not_a_kind(type_node(ty), parameter, file, diagnostics);
            Kind::Type
        },
        TypeSyntax::ParenType(paren) => {
            let mut items = paren
                .items()
                .iter()
                .filter_map(|ty| ty.ok())
                .collect::<Vec<_>>();

            match (items.pop(), items.is_empty()) {
                (Some(inner), true) => kind_of(&inner, parameter, file, diagnostics),
                _ => {
                    not_a_kind(type_node(ty), parameter, file, diagnostics);
                    Kind::Type
                },
            }
        },
        TypeSyntax::ArrowType(arrow) => {
            let from = arrow_parameter_kind(arrow.parameters().ok(), parameter, file, diagnostics);
            let to = arrow.result().ok().map_or(Kind::Type, |result| {
                kind_of(&result, parameter, file, diagnostics)
            });

            Kind::arrow(from, to)
        },
        TypeSyntax::InferType(_) | TypeSyntax::TypeLambda(_) | TypeSyntax::BogusType(_) => {
            not_a_kind(type_node(ty), parameter, file, diagnostics);
            Kind::Type
        },
    }
}

/// Reads the kind on the left of an arrow: one kind, or a parenthesized list of one.
fn arrow_parameter_kind(
    parameters: Option<ArrowParameterList>,
    parameter: &Name,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Kind {
    match parameters {
        Some(ArrowParameterList::ArrowParameter(inner)) => {
            inner
                .ty()
                .ok()
                .map_or(Kind::Type, |ty| kind_of(&ty, parameter, file, diagnostics))
        },
        Some(ArrowParameterList::TupleType(tuple)) => {
            let mut items = tuple
                .items()
                .iter()
                .filter_map(|ty| ty.ok())
                .collect::<Vec<_>>();

            match (items.pop(), items.is_empty()) {
                (Some(inner), true) => kind_of(&inner, parameter, file, diagnostics),
                _ => {
                    not_a_kind(tuple.syntax(), parameter, file, diagnostics);
                    Kind::Type
                },
            }
        },
        None => Kind::Type,
    }
}

/// Whether a written type is the kind `Type`, which is the one name a kind has.
fn is_the_type_kind(path_type: &PathType) -> bool {
    let Ok(path) = path_type.path() else {
        return false;
    };

    if path.qualifier().is_some() {
        return false;
    }

    let Ok(segment) = path.segment() else {
        return false;
    };

    if segment.type_args().is_some() {
        return false;
    }

    let Some(root) = segment.root().ok() else {
        return false;
    };
    let Some(name) = root.as_name() else {
        return false;
    };

    syntax::name_of(name).as_str() == "Type"
}

/// The node a type is written as.
fn type_node(ty: &TypeSyntax) -> &SyntaxNode {
    match ty {
        TypeSyntax::ArrowType(ty) => ty.syntax(),
        TypeSyntax::BogusType(ty) => ty.syntax(),
        TypeSyntax::ImplType(ty) => ty.syntax(),
        TypeSyntax::InferType(ty) => ty.syntax(),
        TypeSyntax::ParenType(ty) => ty.syntax(),
        TypeSyntax::PathType(ty) => ty.syntax(),
        TypeSyntax::TypeLambda(ty) => ty.syntax(),
    }
}

/// Reports a type written where a kind belongs.
fn not_a_kind(
    ty: &SyntaxNode,
    parameter: &Name,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) {
    let error = LoweringError::NotAKind {
        parameter: parameter.clone(),
    };
    let diagnostic = LoweringDiag::new(error, syntax::span(file, ty));

    diagnostics.push(diagnostic);
}
