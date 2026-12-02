//! The coherence of the impl tables of a project ([ADR-0036], [ADR-0038]).
//!
//! A class with associated types needs one canonical equation per projection, so no two public
//! searched impls of it may have unifiable heads ([ADR-0036]). A searched impl in turn covers
//! every parameter of its head, and an explicit impl may not be declared for such a class: two
//! explicit equations could give one projection different results.
//!
//! The pass is project-wide, pure, and deterministic: it reads the canonical surfaces of the
//! project in the order of their modules and reports the places of the impls that disagree.
//!
//! [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md

use mlkc_hir_def::{EntityLoc, ImplLoc, ItemLoc, MemberOwner, ModuleId, TypeVarId, TypeVarOwner};
use mlkc_hir_ty::{CanonicalTypes, ClassType, ImplType, ModuleTypes, Ty};

use crate::diagnostic::{TypeDiag, TypeError, TypePlace};

/// One incoherence of the impl tables, and the module its place is read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoherenceDiag {
    /// The module that declares the impl the diagnostic is about.
    module: ModuleId,
    /// The error, and the impl it is written at.
    diag: TypeDiag,
}

impl CoherenceDiag {
    /// The module that declares the impl.
    pub fn module(&self) -> ModuleId {
        self.module
    }

    /// The error, and where it is.
    pub fn diag(&self) -> &TypeDiag {
        &self.diag
    }
}

/// Checks the impl tables of the canonical surfaces of a project ([ADR-0036], [ADR-0038]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
pub fn check_coherence(canonical: &CanonicalTypes) -> Vec<CoherenceDiag> {
    let surfaces: Vec<_> = canonical.modules().collect();
    let mut found = Vec::new();
    let mut overlapping: Vec<(EntityLoc<ImplLoc>, Vec<Ty>)> = Vec::new();

    for (_, surface) in &surfaces {
        for (implementation, shape) in surface.impls() {
            let Some(head) = shape.head() else {
                continue;
            };
            let Some(class) = class_of(canonical, head.class()) else {
                continue;
            };

            if !shape.is_public() {
                continue;
            }

            if shape.is_explicit() {
                if !class.associates().is_empty() {
                    found.push(diag(
                        implementation,
                        TypeError::ExplicitImplWithAssociatedTypes {
                            implementation: implementation.item.clone(),
                        },
                    ));
                }

                continue;
            }

            if let Some(parameter) = uncovered_parameter(shape, head.args()) {
                found.push(diag(implementation, TypeError::UncoveredImplParameter {
                    implementation: implementation.item.clone(),
                    parameter,
                }));
            }

            if !class.associates().is_empty() {
                check_members(
                    implementation,
                    class,
                    head.args(),
                    canonical,
                    surface,
                    &mut found,
                );
                overlapping.push((implementation.clone(), head.args().to_vec()));
            }
        }
    }

    for (index, (first, first_args)) in overlapping.iter().enumerate() {
        for (second, second_args) in &overlapping[index + 1..] {
            if unify_heads(first, first_args, second, second_args) {
                found.push(diag(second, TypeError::OverlappingImpls {
                    first: first.item.clone(),
                    second: second.item.clone(),
                }));
            }
        }
    }

    found
}

/// Checks the members an impl of a class with associated types provides ([ADR-0036]).
///
/// The type the class declares is read at the head's arguments and reduced to its normal form,
/// and it is compared with the type the impl wrote. A class without associated types is compared
/// by the surface pass, before the canonical types exist.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_members(
    implementation: &EntityLoc<ImplLoc>,
    class: &ClassType,
    head: &[Ty],
    canonical: &CanonicalTypes,
    surface: &ModuleTypes,
    found: &mut Vec<CoherenceDiag>,
) {
    for method in class.methods() {
        let member = surface.members().find(|(loc, _)| {
            loc.name == method.member().name
                && matches!(&loc.owner, MemberOwner::Impl(owner) if owner == implementation)
        });
        let Some((loc, member_ty)) = member else {
            continue;
        };

        // A member with its own type parameters is compared by the pass that reads it, if it
        // has no projection to reduce; the alpha-renaming of two members is not written yet.
        if has_member_params(method.ty()) || has_member_params(member_ty) {
            continue;
        }

        let expected = method.ty().substitute(class.parameters(), head);
        let expected = canonical.normalize(&expected);

        if expected != *member_ty {
            found.push(diag(implementation, TypeError::MemberTypeMismatch {
                implementation: implementation.item.clone(),
                member: loc.name.clone(),
                expected,
                found: member_ty.clone(),
            }));
        }
    }
}

/// Whether a type names a parameter of a class or impl member.
fn has_member_params(ty: &Ty) -> bool {
    match ty {
        Ty::Param(var) => matches!(var.owner, TypeVarOwner::Member(_)),
        Ty::Adt { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. }
        | Ty::App { args, .. } => args.iter().any(has_member_params),
        Ty::Fn { params, ret } => params.iter().any(has_member_params) || has_member_params(ret),
        Ty::Lam { body, .. } => has_member_params(body),
        Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}

/// The diagnostic of `error` at the impl `implementation`.
fn diag(implementation: &EntityLoc<ImplLoc>, error: TypeError) -> CoherenceDiag {
    CoherenceDiag {
        module: implementation.module,
        diag: TypeDiag::new(
            error,
            TypePlace::Entity(ItemLoc::Impl(implementation.item.clone())),
        ),
    }
}

/// The shape of a class, from the surface of the module that declares it.
fn class_of<'a>(
    canonical: &'a CanonicalTypes,
    class: &mlkc_hir_def::EntityLoc<mlkc_hir_def::ClassLoc>,
) -> Option<&'a ClassType> {
    canonical.types(class.module)?.class(class)
}

/// Whether the head of a searched impl covers every parameter it declares ([ADR-0036]).
///
/// A parameter is covered when at least one of its occurrences is inside a constructor, an
/// application, or a type lambda; one that occurs only bare is free, and a searched impl may
/// not leave one free.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn uncovered_parameter(shape: &ImplType, args: &[Ty]) -> Option<usize> {
    shape.parameters().iter().position(|parameter| {
        let Ty::Param(var) = parameter else {
            return false;
        };

        !args.iter().any(|arg| covered_occurrence(arg, var))
    })
}

/// Whether `var` occurs in `ty` anywhere but as the whole type.
fn covered_occurrence(ty: &Ty, var: &TypeVarId) -> bool {
    match ty {
        Ty::Param(_) => false,
        Ty::Adt { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. }
        | Ty::App { args, .. } => args.iter().any(|arg| occurs(arg, var)),
        Ty::Fn { params, ret } => params.iter().any(|param| occurs(param, var)) || occurs(ret, var),
        Ty::Lam { body, .. } => occurs(body, var),
        Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}

/// Whether `var` occurs in `ty`.
fn occurs(ty: &Ty, var: &TypeVarId) -> bool {
    match ty {
        Ty::Param(found) => found == var,
        Ty::Adt { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. }
        | Ty::App { args, .. } => args.iter().any(|arg| occurs(arg, var)),
        Ty::Fn { params, ret } => params.iter().any(|param| occurs(param, var)) || occurs(ret, var),
        Ty::Lam { body, .. } => occurs(body, var),
        Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}

/// A binding of the unification: the impl a parameter belongs to, and the parameter.
type Binding = ((u8, TypeVarId), Ty);

/// Whether the two heads have a substitution that makes them one type ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn unify_heads(
    first: &EntityLoc<ImplLoc>,
    first_args: &[Ty],
    second: &EntityLoc<ImplLoc>,
    second_args: &[Ty],
) -> bool {
    if first_args.len() != second_args.len() {
        return false;
    }

    let mut bindings = Vec::new();

    first_args
        .iter()
        .zip(second_args)
        .all(|(left, right)| unify(left, first, right, second, &mut bindings))
}

/// One-way unification of two head arguments, with the parameters of both impls flexible.
fn unify(
    left: &Ty,
    first: &EntityLoc<ImplLoc>,
    right: &Ty,
    second: &EntityLoc<ImplLoc>,
    bindings: &mut Vec<Binding>,
) -> bool {
    if let Some(var) = parameter_of(left, first) {
        return bind(0, &var, right, first, second, bindings);
    }

    if let Some(var) = parameter_of(right, second) {
        return bind(1, &var, left, first, second, bindings);
    }

    match (left, right) {
        (Ty::Error, _) | (_, Ty::Error) => true,
        (
            Ty::Adt {
                adt: left,
                args: left_args,
            },
            Ty::Adt {
                adt: right,
                args: right_args,
            },
        ) => left == right && unify_all(left_args, first, right_args, second, bindings),
        (
            Ty::Project {
                class: left_class,
                assoc: left_assoc,
                args: left_args,
            },
            Ty::Project {
                class: right_class,
                assoc: right_assoc,
                args: right_args,
            },
        ) => {
            left_class == right_class
                && left_assoc == right_assoc
                && unify_all(left_args, first, right_args, second, bindings)
        },
        (
            Ty::Dict {
                class: left_class,
                args: left_args,
            },
            Ty::Dict {
                class: right_class,
                args: right_args,
            },
        ) => left_class == right_class && unify_all(left_args, first, right_args, second, bindings),
        (
            Ty::App {
                fun: left_fun,
                args: left_args,
            },
            Ty::App {
                fun: right_fun,
                args: right_args,
            },
        ) => {
            unify(left_fun, first, right_fun, second, bindings)
                && unify_all(left_args, first, right_args, second, bindings)
        },
        (
            Ty::Fn {
                params: left_params,
                ret: left_ret,
            },
            Ty::Fn {
                params: right_params,
                ret: right_ret,
            },
        ) => {
            unify_all(left_params, first, right_params, second, bindings)
                && unify(left_ret, first, right_ret, second, bindings)
        },
        (
            Ty::Lam {
                binder: left_binder,
                kind: left_kind,
                body: left_body,
            },
            Ty::Lam {
                binder: right_binder,
                kind: right_kind,
                body: right_body,
            },
        ) => {
            left_binder == right_binder
                && left_kind == right_kind
                && unify(left_body, first, right_body, second, bindings)
        },
        (Ty::Param(_), Ty::Param(_)) | (Ty::Arrow, Ty::Arrow) | (Ty::Bound(_), Ty::Bound(_)) => {
            left == right
        },
        _ => false,
    }
}

/// Unification of two argument lists.
fn unify_all(
    left: &[Ty],
    first: &EntityLoc<ImplLoc>,
    right: &[Ty],
    second: &EntityLoc<ImplLoc>,
    bindings: &mut Vec<Binding>,
) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| unify(left, first, right, second, bindings))
}

/// The parameter of `implementation` that `ty` is, if `ty` is one.
fn parameter_of(ty: &Ty, implementation: &EntityLoc<ImplLoc>) -> Option<TypeVarId> {
    let Ty::Param(var) = ty else {
        return None;
    };

    matches!(&var.owner, TypeVarOwner::Entity(owner) if owner == &EntityLoc::from(implementation.clone()))
        .then(|| var.clone())
}

/// Binds the parameter of one side, or checks it against what it already bound.
fn bind(
    side: u8,
    var: &TypeVarId,
    ty: &Ty,
    first: &EntityLoc<ImplLoc>,
    second: &EntityLoc<ImplLoc>,
    bindings: &mut Vec<Binding>,
) -> bool {
    let key = (side, var.clone());

    if let Some(bound) = bindings
        .iter()
        .find(|(bound, _)| *bound == key)
        .map(|(_, bound)| bound.clone())
    {
        return unify(&bound, first, ty, second, bindings);
    }

    if occurs_for(ty, &key, first, second) {
        return false;
    }

    bindings.push((key, ty.clone()));

    true
}

/// Whether the parameter a binding names occurs in `ty`.
fn occurs_for(
    ty: &Ty,
    key: &(u8, TypeVarId),
    first: &EntityLoc<ImplLoc>,
    second: &EntityLoc<ImplLoc>,
) -> bool {
    let (side, var) = key;

    match ty {
        Ty::Param(found) => {
            found == var && parameter_of(ty, if *side == 0 { first } else { second }).is_some()
        },
        Ty::Adt { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. }
        | Ty::App { args, .. } => args.iter().any(|arg| occurs_for(arg, key, first, second)),
        Ty::Fn { params, ret } => {
            params
                .iter()
                .any(|param| occurs_for(param, key, first, second))
                || occurs_for(ret, key, first, second)
        },
        Ty::Lam { body, .. } => occurs_for(body, key, first, second),
        Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}
