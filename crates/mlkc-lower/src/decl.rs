//! What a declaration says about a function: its parameters, and the type of its result.

use mlkc_hir_def::{
    ConstraintData, ConstraintEquationData, ConstraintListData, DictionaryEntryData, EntryData,
    Name, ParamData, Signature, TypeRef, Visibility,
};
use mlkc_rowan::{AstNode, SyntaxResult};
use mlkc_syntax::{
    AnyParameter, Attribute, AttributeList, Constraint, ConstraintList, DictionaryEntry,
    DictionaryList, FunDecl, Name as NameSyntax, Parameter, SyntaxToken, Type, TypeArgs,
};
use mlkc_vfs::FileId;

use crate::{LoweringDiag, pat, syntax, ty};

/// The visibility a declaration is written with.
///
/// The language writes `pub` in front of a declaration and nothing else: a declaration
/// without it is visible inside its module, which is what the default visibility is.
pub(crate) fn visibility(token: Option<SyntaxToken>) -> Visibility {
    if token.is_some() {
        Visibility::Public
    } else {
        Visibility::default()
    }
}

/// The attributes an attribute list carries, in the order they are written.
pub(crate) fn attributes(list: &AttributeList) -> Vec<Attribute> {
    list.syntax()
        .children()
        .filter_map(Attribute::cast)
        .collect()
}

/// The constraints a declaration binds between its type parameters and its values.
pub(crate) fn constraints(
    decl: &FunDecl,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> ConstraintListData {
    decl.constraints()
        .map_or_else(ConstraintListData::default, |list| {
            constraints_of(&list, file, diagnostics)
        })
}

/// The constraints of a constraint list, in the order they are written.
pub(crate) fn constraints_of(
    list: &ConstraintList,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> ConstraintListData {
    let mut data = ConstraintListData::default();

    for node in list.constraints().syntax().children() {
        let Some(constraint) = Constraint::cast(node) else {
            continue;
        };

        match constraint {
            Constraint::ConstraintBinder(binder) => {
                let name = syntax::name(binder.name());
                let ty = ty::type_ref(binder.ty().ok(), file, diagnostics);

                data.binders.push(ConstraintData { name, ty });
            },
            Constraint::ConstraintEquation(equation) => {
                let lhs = ty::type_ref(equation.lhs().ok(), file, diagnostics);
                let rhs = ty::type_ref(equation.rhs().ok(), file, diagnostics);

                data.equations.push(ConstraintEquationData { lhs, rhs });
            },
        }
    }

    data
}

/// The type arguments a name is applied to, in the order they are written.
pub(crate) fn type_args(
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
        .filter_map(Type::cast)
        .map(|ty| ty::type_of(ty, file, diagnostics))
        .collect()
}

/// A dictionary expression: the name it passes, the type arguments it is applied to, and the
/// dictionaries its own context takes.
pub(crate) fn entry(
    name: SyntaxResult<NameSyntax>,
    type_args_written: Option<TypeArgs>,
    dictionaries_written: Option<DictionaryList>,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> EntryData {
    let name = syntax::name(name);

    EntryData {
        name,
        type_args: type_args(type_args_written, file, diagnostics),
        dictionaries: dictionaries(dictionaries_written, file, diagnostics),
    }
}

/// The dictionaries of a list, in the order they are written.
pub(crate) fn dictionaries(
    list: Option<DictionaryList>,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Vec<DictionaryEntryData> {
    let Some(list) = list else {
        return Vec::new();
    };

    list.entries()
        .syntax()
        .children()
        .filter_map(DictionaryEntry::cast)
        .map(|entry| {
            match entry {
                DictionaryEntry::Entry(entry) => {
                    DictionaryEntryData::Plain(self::entry(
                        entry.name(),
                        entry.type_args(),
                        entry.dictionaries(),
                        file,
                        diagnostics,
                    ))
                },
                DictionaryEntry::DictionaryEntryNamed(named) => {
                    let binder = syntax::name(named.binder());

                    let entry = match named.entry() {
                        Ok(entry) => {
                            self::entry(
                                entry.name(),
                                entry.type_args(),
                                entry.dictionaries(),
                                file,
                                diagnostics,
                            )
                        },
                        Err(_) => {
                            EntryData {
                                name: Name::missing(),
                                type_args: Vec::new(),
                                dictionaries: Vec::new(),
                            }
                        },
                    };

                    DictionaryEntryData::Named { binder, entry }
                },
            }
        })
        .collect()
}

/// The signature a function declares: what a caller reads.
///
/// A function that declares no return type has none here as well: the type of its result is
/// not written down, and inferring it is a pass of its own, which is why the HIR keeps "not
/// written" apart from the `_` a module writes to mean "inferred".
pub(crate) fn signature(
    decl: &FunDecl,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> Signature {
    let params = parameters(decl)
        .iter()
        .map(|parameter| parameter_of(parameter, file, diagnostics))
        .collect();

    Signature {
        params,
        ret: ret(decl, file, diagnostics),
    }
}

/// The type a function declares for its result.
fn ret(decl: &FunDecl, file: FileId, diagnostics: &mut Vec<LoweringDiag>) -> Option<TypeRef> {
    let annotation = decl.return_type_annotation()?;

    Some(ty::type_ref(
        annotation.return_type().ok(),
        file,
        diagnostics,
    ))
}

/// The parameters of a declaration, in the order they are written.
///
/// A parameter the parser could not read at all is one of them, and `None` stands for it: the
/// declaration wrote an argument list of this arity, and neither the pattern nor the type of
/// the one that broke is there. A parameter whose pattern alone broke is `Some`, and what
/// a caller reads of it is the type the module did write. What a caller reads is therefore
/// the arity the module wrote, and a reader of the HIR sees that the parameter is broken
/// rather than a function that takes one argument fewer.
pub(crate) fn parameters(decl: &FunDecl) -> Vec<Option<Parameter>> {
    let Ok(parameters) = decl.parameters() else {
        return Vec::new();
    };

    parameters
        .items()
        .syntax()
        .children()
        .map(|node| {
            match AnyParameter::cast(node) {
                Some(AnyParameter::Parameter(parameter)) => Some(parameter),
                Some(AnyParameter::BogusParameter(_)) | None => None,
            }
        })
        .collect()
}

/// One parameter of a signature: what a caller reads of it, which is its type.
///
/// What the parameter binds is not part of a signature: the pattern is the body's, and the
/// body of the function is where it is lowered.
fn parameter_of(
    parameter: &Option<Parameter>,
    file: FileId,
    diagnostics: &mut Vec<LoweringDiag>,
) -> ParamData {
    let ty = parameter.as_ref().and_then(|parameter| {
        parameter
            .type_annotation()
            .map(|annotation| ty::type_ref(annotation.ty().ok(), file, diagnostics))
    });

    ParamData { ty }
}

/// The name a parameter binds, if it binds one.
pub(crate) fn parameter_name(parameter: &Parameter) -> Option<Name> {
    parameter.pat().ok().and_then(|pattern| pat::name(&pattern))
}
