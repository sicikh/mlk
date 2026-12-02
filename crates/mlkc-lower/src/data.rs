//! Reading the shape of a data declaration, wherever it is written.
//!
//! A data type is declared in a module and in a `local` block, and both declarations name the
//! same things: parameters, header fields, constructors, and the fields of each. What tells the
//! two apart is not the shape but what the shape means outside the declaration, so the shape is
//! read once here, and the two lowerings decide what to keep of it ([ADR-0035]).
//!
//! [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md

use mlkc_hir_def::{
    FieldData, Name, PathAnchor, PathData, PathRoot, TypeParameterData, TypeRef, Visibility,
};
use mlkc_rowan::{AstNode, AstSeparatedList};
use mlkc_span::Span;
use mlkc_syntax::{AdtDecl, AdtField, AdtFields, Constructor as ConstructorSyntax};
use mlkc_vfs::FileId;

use crate::{LoweringDiag, LoweringError, syntax, ty};

/// One field of a data type as the lowering reads it, with where it is written.
pub(crate) struct LoweredField {
    pub(crate) data: FieldData,
    pub(crate) span: Span,
    pub(crate) positional: bool,
}

/// One constructor of a data type as the lowering reads it, with where its name is written.
pub(crate) struct LoweredConstructor {
    pub(crate) name: Name,
    pub(crate) name_span: Span,
    pub(crate) visibility: Visibility,
    pub(crate) fields: Vec<LoweredField>,
}

/// The fields and constructors a data declaration writes, validated.
pub(crate) struct Shape {
    /// The header fields, empty when the declaration writes none.
    pub(crate) header: Vec<LoweredField>,
    /// The constructors, in the order they are written.
    pub(crate) constructors: Vec<LoweredConstructor>,
}

/// Reads and validates the fields and constructors of a data declaration.
///
/// `visibility` is the visibility the data type is declared with: a constructor that writes none
/// is as visible as its type. A local data type is visible in its block whatever the module
/// surface says: `local` says the shape is read the same way, and an explicit `private` on
/// a constructor of it is reported as the redundant modifier it is ([ADR-0035]).
///
/// A field list written after the name is a header when constructors follow it, and the fields
/// of a short-form constructor when none does. The constructors after the `=` are the
/// alternatives of the type, and a short-form declaration has one constructor named after the
/// type.
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
pub(crate) fn shape(
    decl: &AdtDecl,
    visibility: Visibility,
    local: bool,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Shape {
    let data_name = syntax::name(decl.name());

    let header = if decl.constructors().is_some() {
        decl.fields()
            .map_or_else(Vec::new, |fields| fields_of(&fields, file, diagnostics))
    } else {
        Vec::new()
    };

    let mut constructors = Vec::new();

    match decl.constructors() {
        Some(alternatives) => {
            for constructor in alternatives
                .constructors()
                .iter()
                .filter_map(|ctor| ctor.ok())
            {
                constructors.push(constructor_of(
                    &constructor,
                    &data_name,
                    visibility,
                    local,
                    file,
                    diagnostics,
                ));
            }
        },
        // A short form has one constructor named after the type, and its fields are the
        // ones written after the name.
        None => {
            if let Some(fields) = decl.fields() {
                let fields = fields_of(&fields, file, diagnostics);
                constructors.push(LoweredConstructor {
                    name: data_name.clone(),
                    name_span: name_span(decl.name(), decl.syntax(), file),
                    visibility,
                    fields,
                });
            }
        },
    }

    repeated_constructor_names(&data_name, &constructors, diagnostics);
    cased_constructors(&data_name, &constructors, diagnostics);
    header_fields(&data_name, &header, diagnostics);

    let header_labels: Vec<Name> = header
        .iter()
        .filter_map(|field| field.data.label.clone())
        .collect();

    for constructor in &constructors {
        constructor_fields(
            &data_name,
            constructor,
            &header_labels,
            header.is_empty(),
            diagnostics,
        );
    }

    Shape {
        header,
        constructors,
    }
}

/// The head of the impl a `deriving` clause generates: the class applied to the data at its
/// parameters ([ADR-0039]).
///
/// The path of the data is left unresolved: a data type of a module and one of a body are the
/// same shape here, and the resolution of the declaration it is written in anchors it.
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
pub(crate) fn derive_head(
    class: &TypeRef,
    data: &Name,
    parameters: &[TypeParameterData],
) -> TypeRef {
    let data_app = TypeRef::Path(PathData {
        root: PathRoot::Named(data.clone()),
        root_args: parameters
            .iter()
            .map(|parameter| {
                TypeRef::Path(PathData::ident(
                    parameter.name.clone(),
                    PathAnchor::Unresolved,
                ))
            })
            .collect(),
        segments: Vec::new(),
        anchor: PathAnchor::Unresolved,
    });

    let TypeRef::Path(mut path) = class.clone() else {
        return TypeRef::Missing;
    };

    match path.segments.last_mut() {
        Some(segment) => segment.args.push(data_app),
        None => path.root_args.push(data_app),
    }

    TypeRef::Path(path)
}

/// Whether a name begins with an uppercase letter.
///
/// A constructor begins with an uppercase letter and a binding does not, which is what tells
/// the two apart where both are written as a name. A name the case convention calls caseless
/// --- one whose first letter has no case --- is not cased ([ADR-0035]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
pub(crate) fn is_cased(name: &Name) -> bool {
    name.as_str().chars().next().is_some_and(char::is_uppercase)
}

/// The span a name is written at, or the declaration it is read from when it is missing.
fn name_span(
    name: mlkc_rowan::SyntaxResult<mlkc_syntax::Name>,
    fallback: &mlkc_syntax::SyntaxNode,
    file: FileId,
) -> Span {
    match name.ok() {
        Some(name) => syntax::span(file, name.syntax()),
        None => syntax::span(file, fallback),
    }
}

/// Lowers one constructor of a data type.
fn constructor_of(
    constructor: &ConstructorSyntax,
    data_name: &Name,
    data_visibility: Visibility,
    local: bool,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> LoweredConstructor {
    let name = syntax::name(constructor.name());
    let visibility = if constructor.visibility_token().is_some() {
        if local {
            // The block is the whole visibility of a local data type: the modifier says
            // nothing, and what it writes is a warning ([ADR-0035]).
            //
            // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
            let error = LoweringError::LocalPrivateConstructor {
                data: data_name.clone(),
                constructor: name.clone(),
            };
            let diagnostic = LoweringDiag::new(
                error,
                name_span(constructor.name(), constructor.syntax(), file),
            );

            diagnostics.push(diagnostic);

            Visibility::Public
        } else {
            Visibility::Private
        }
    } else {
        data_visibility
    };
    let fields = constructor
        .fields()
        .map_or_else(Vec::new, |fields| fields_of(&fields, file, diagnostics));

    LoweredConstructor {
        name,
        name_span: name_span(constructor.name(), constructor.syntax(), file),
        visibility,
        fields,
    }
}

/// Lowers the fields of a data type or of a constructor.
fn fields_of(
    fields: &AdtFields,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Vec<LoweredField> {
    fields
        .fields()
        .iter()
        .filter_map(|field| field.ok())
        .map(|field| {
            let (label, ty, node, positional) = match &field {
                AdtField::NamedField(named) => {
                    (
                        Some(syntax::name(named.name())),
                        named.ty().ok(),
                        named.syntax().clone(),
                        false,
                    )
                },
                AdtField::PositionalField(positional) => {
                    (
                        None,
                        positional.ty().ok(),
                        positional.syntax().clone(),
                        true,
                    )
                },
            };

            LoweredField {
                data: FieldData {
                    label,
                    ty: ty::type_ref(ty, file, diagnostics),
                },
                span: syntax::span(file, &node),
                positional,
            }
        })
        .collect()
}

/// Reports a constructor name another constructor of the same type is written with.
fn repeated_constructor_names(
    data: &Name,
    constructors: &[LoweredConstructor],
    diagnostics: &mut Vec<LoweringDiag>,
) {
    let mut seen: Vec<Name> = Vec::new();

    for constructor in constructors {
        if !seen.contains(&constructor.name) {
            seen.push(constructor.name.clone());
            continue;
        }

        let error = LoweringError::DuplicateConstructorName {
            data: data.clone(),
            name: constructor.name.clone(),
        };
        let diagnostic = LoweringDiag::new(error, constructor.name_span);

        diagnostics.push(diagnostic);
    }
}

/// Reports a constructor whose name does not begin with an uppercase letter.
fn cased_constructors(
    data: &Name,
    constructors: &[LoweredConstructor],
    diagnostics: &mut Vec<LoweringDiag>,
) {
    for constructor in constructors {
        if is_cased(&constructor.name) {
            continue;
        }

        let error = LoweringError::ConstructorNotCased {
            data: data.clone(),
            name: constructor.name.clone(),
        };
        let diagnostic = LoweringDiag::new(error, constructor.name_span);

        diagnostics.push(diagnostic);
    }
}

/// Reports a header that repeats a label or writes a field positionally.
fn header_fields(data: &Name, header: &[LoweredField], diagnostics: &mut Vec<LoweringDiag>) {
    let mut seen: Vec<Name> = Vec::new();

    for field in header {
        if field.positional {
            let error = LoweringError::PositionalFieldWithoutAName {
                data: data.clone(),
                constructor: None,
            };
            let diagnostic = LoweringDiag::new(error, field.span);

            diagnostics.push(diagnostic);
            continue;
        }

        let Some(label) = &field.data.label else {
            continue;
        };

        if !seen.contains(label) {
            seen.push(label.clone());
            continue;
        }

        let error = LoweringError::DuplicateFieldLabel {
            data: data.clone(),
            constructor: None,
            name: label.clone(),
        };
        let diagnostic = LoweringDiag::new(error, field.span);

        diagnostics.push(diagnostic);
    }
}

/// Reports what is wrong with the own fields of one constructor: a repeated label, a label
/// the header declares, and a positional field where the full field list requires names.
fn constructor_fields(
    data: &Name,
    constructor: &LoweredConstructor,
    header_labels: &[Name],
    header_is_empty: bool,
    diagnostics: &mut Vec<LoweringDiag>,
) {
    let mut seen: Vec<Name> = Vec::new();

    for field in &constructor.fields {
        if let Some(label) = &field.data.label {
            if seen.contains(label) {
                let error = LoweringError::DuplicateFieldLabel {
                    data: data.clone(),
                    constructor: Some(constructor.name.clone()),
                    name: label.clone(),
                };
                let diagnostic = LoweringDiag::new(error, field.span);

                diagnostics.push(diagnostic);
            } else {
                seen.push(label.clone());
            }

            if header_labels.contains(label) {
                let error = LoweringError::ConstructorFieldRepeatsHeader {
                    data: data.clone(),
                    constructor: constructor.name.clone(),
                    name: label.clone(),
                };
                let diagnostic = LoweringDiag::new(error, field.span);

                diagnostics.push(diagnostic);
            }
        }
    }

    let positional = constructor.fields.iter().any(|field| field.positional);

    if positional && (!header_is_empty || constructor.fields.len() != 1) {
        let error = LoweringError::PositionalFieldWithoutAName {
            data: data.clone(),
            constructor: Some(constructor.name.clone()),
        };
        let diagnostic = LoweringDiag::new(error, constructor.name_span);

        diagnostics.push(diagnostic);
    }
}
