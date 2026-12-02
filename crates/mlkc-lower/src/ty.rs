//! A type as a module wrote it.

use mlkc_hir_def::TypeRef;
use mlkc_rowan::AstSeparatedList;
use mlkc_syntax::{ArrowParameterList, Type as TypeSyntax};
use mlkc_vfs::FileId;

use crate::{LoweringDiag, path};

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
        TypeSyntax::BogusType(_) => TypeRef::Missing,
    }
}
