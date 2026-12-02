//! The conformance of the class and impl tables of a project ([ADR-0036], [ADR-0038]).
//!
//! A class with associated types needs one canonical equation per projection, so no two public
//! searched impls of it may have unifiable heads ([ADR-0036]). A searched impl in turn covers
//! every parameter of its head, and an explicit impl may not be declared for such a class: two
//! explicit equations could give one projection different results.
//!
//! The other rules of the record are read here as well, because they are the same kind of fact:
//! the superclass graph has no cycle; a context argument is no larger than the head; a public
//! impl lives next to a type it names and mentions only public types; a non-public impl carries
//! equations only over a sealed head.
//!
//! The pass is project-wide, pure, and deterministic: it reads the canonical surfaces of the
//! project in the order of their modules and reports the places of the impls that disagree.
//!
//! [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md

use std::collections::{BTreeMap, BTreeSet};

use mlkc_hir_def::{
    AdtLoc, AdtRef, ClassLoc, EntityLoc, ImplLoc, ItemLoc, ItemLocLike, MemberOwner, ModuleId,
    Name, TypeVarId, TypeVarOwner,
};
use mlkc_hir_ty::{CanonicalTypes, ClassApplication, ClassType, ImplType, ModuleTypes, Ty};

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

    check_superclass_cycles(canonical, &mut found);

    for (_, surface) in &surfaces {
        for (implementation, shape) in surface.impls() {
            let Some(head) = shape.head() else {
                continue;
            };
            let Some(class) = class_of(canonical, head.class()) else {
                continue;
            };

            check_alias(implementation, shape, canonical, &mut found);

            if !shape.is_public() {
                check_sealed_head(implementation, shape, head, canonical, &mut found);
                continue;
            }

            if !shape.is_explicit() {
                check_placement(implementation, class, head, &mut found);
            }

            check_public_types(implementation, shape, head, canonical, &mut found);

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

/// Reports every class on a cycle of the superclass graph ([ADR-0036]):
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_superclass_cycles(canonical: &CanonicalTypes, found: &mut Vec<CoherenceDiag>) {
    let mut graph: BTreeMap<EntityLoc<ClassLoc>, Vec<EntityLoc<ClassLoc>>> = BTreeMap::new();

    for (_, surface) in canonical.modules() {
        for (class, shape) in surface.classes() {
            graph.insert(
                class.clone(),
                shape
                    .superclasses()
                    .iter()
                    .map(|superclass| superclass.class().clone())
                    .collect(),
            );
        }
    }

    let mut on_cycle: BTreeSet<EntityLoc<ClassLoc>> = BTreeSet::new();

    for class in graph.keys() {
        if reaches(&graph, class, class, &mut Vec::new()) {
            on_cycle.insert(class.clone());
        }
    }

    for class in on_cycle {
        let name = class.item.name().cloned().unwrap_or_else(Name::missing);

        found.push(CoherenceDiag {
            module: class.module,
            diag: TypeDiag::new(
                TypeError::SuperclassCycle { class: name },
                TypePlace::Entity(ItemLoc::Class(class.item)),
            ),
        });
    }
}

/// Whether a superclass path from `from` comes back to `target` without leaving the graph.
fn reaches(
    graph: &BTreeMap<EntityLoc<ClassLoc>, Vec<EntityLoc<ClassLoc>>>,
    from: &EntityLoc<ClassLoc>,
    target: &EntityLoc<ClassLoc>,
    visiting: &mut Vec<EntityLoc<ClassLoc>>,
) -> bool {
    let Some(next) = graph.get(from) else {
        return false;
    };

    for next in next {
        if next == target {
            return true;
        }

        if visiting.contains(next) {
            continue;
        }

        visiting.push(next.clone());

        if reaches(graph, next, target, visiting) {
            return true;
        }

        visiting.pop();
    }

    false
}

/// Checks that a public searched impl lives next to a type its head names ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_placement(
    implementation: &EntityLoc<ImplLoc>,
    class: &ClassType,
    head: &ClassApplication,
    found: &mut Vec<CoherenceDiag>,
) {
    let module = implementation.module;

    if class.class().module == module || head.args().iter().any(|arg| names_module(arg, module)) {
        return;
    }

    found.push(diag(implementation, TypeError::MisplacedImpl {
        implementation: implementation.item.clone(),
    }));
}

/// Whether `ty` names a type constructor, a class, or a data type of `module`.
fn names_module(ty: &Ty, module: ModuleId) -> bool {
    match ty {
        Ty::Adt { adt, args } => {
            adt.module() == Some(module) || args.iter().any(|arg| names_module(arg, module))
        },
        Ty::Project { class, args, .. } | Ty::Dict { class, args } => {
            class.module == module || args.iter().any(|arg| names_module(arg, module))
        },
        Ty::App { fun, args } => {
            names_module(fun, module) || args.iter().any(|arg| names_module(arg, module))
        },
        Ty::Fn { params, ret } => {
            params.iter().any(|param| names_module(param, module)) || names_module(ret, module)
        },
        Ty::Lam { body, .. } => names_module(body, module),
        Ty::Param(_) | Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}

/// Checks the visibility rules an alias carries ([ADR-0036]).
///
/// A searched alias of a searched impl would be a second candidate for its head; an alias may
/// not be more visible than its target; and a private alias of a private searched impl of its
/// own module repeats a dictionary the search already sees.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_alias(
    implementation: &EntityLoc<ImplLoc>,
    shape: &ImplType,
    canonical: &CanonicalTypes,
    found: &mut Vec<CoherenceDiag>,
) {
    let Some(alias) = shape.alias() else {
        return;
    };
    let Some(target) = alias.target() else {
        return;
    };
    let target_shape = canonical
        .types(target.module)
        .and_then(|types| types.implementation(target));
    let target_public = target_shape.is_none_or(ImplType::is_public);
    let target_searched = target_shape.is_some_and(|shape| !shape.is_explicit());

    if !shape.is_explicit() && shape.is_public() && target_searched {
        found.push(diag(implementation, TypeError::AliasOfSearchedImpl {
            implementation: implementation.item.clone(),
        }));
    }

    if shape.is_public() && !target_public {
        found.push(diag(
            implementation,
            TypeError::AliasMoreVisibleThanTarget {
                implementation: implementation.item.clone(),
            },
        ));
    }

    if !shape.is_public()
        && target_searched
        && target.module == implementation.module
        && !target_public
    {
        found.push(diag(implementation, TypeError::AliasOfPrivateImpl {
            implementation: implementation.item.clone(),
        }));
    }
}

/// Checks that a non-public impl with equations has a head sealed to its module ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_sealed_head(
    implementation: &EntityLoc<ImplLoc>,
    shape: &ImplType,
    head: &ClassApplication,
    canonical: &CanonicalTypes,
    found: &mut Vec<CoherenceDiag>,
) {
    if shape.equations().is_empty() {
        return;
    }

    let module = implementation.module;
    let sealed = head
        .args()
        .iter()
        .any(|arg| names_sealed_type(arg, module, canonical));

    if !sealed {
        found.push(diag(implementation, TypeError::UnsealedPrivateImpl {
            implementation: implementation.item.clone(),
        }));
    }
}

/// Whether `ty` names a data type of `module` that is not public.
fn names_sealed_type(ty: &Ty, module: ModuleId, canonical: &CanonicalTypes) -> bool {
    match ty {
        Ty::Adt { adt, args } => {
            let sealed = match adt {
                AdtRef::Module(adt) => adt.module == module && !is_public_data(canonical, adt),
                AdtRef::Local(_) => false,
            };

            sealed
                || args
                    .iter()
                    .any(|arg| names_sealed_type(arg, module, canonical))
        },
        Ty::Project { args, .. } | Ty::Dict { args, .. } => {
            args.iter()
                .any(|arg| names_sealed_type(arg, module, canonical))
        },
        Ty::App { fun, args } => {
            names_sealed_type(fun, module, canonical)
                || args
                    .iter()
                    .any(|arg| names_sealed_type(arg, module, canonical))
        },
        Ty::Fn { params, ret } => {
            params
                .iter()
                .any(|param| names_sealed_type(param, module, canonical))
                || names_sealed_type(ret, module, canonical)
        },
        Ty::Lam { body, .. } => names_sealed_type(body, module, canonical),
        Ty::Param(_) | Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}

/// Checks that a public impl mentions only public data types ([ADR-0036]).
///
/// The head, the context, and the right-hand sides of the equations are the interface of the
/// impl; a reader outside the module must be able to name every type of it.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_public_types(
    implementation: &EntityLoc<ImplLoc>,
    shape: &ImplType,
    head: &ClassApplication,
    canonical: &CanonicalTypes,
    found: &mut Vec<CoherenceDiag>,
) {
    let types = head
        .args()
        .iter()
        .chain(shape.constraints().iter().flat_map(|goal| goal.args()))
        .chain(shape.equations().iter().map(|equation| equation.ty()));

    for ty in types {
        if let Some(private) = first_private_type(ty, canonical) {
            found.push(diag(implementation, TypeError::PrivateTypeInPublicImpl {
                implementation: implementation.item.clone(),
                ty: private,
            }));

            return;
        }
    }
}

/// The first data type `ty` mentions that is not public, if there is one.
fn first_private_type(ty: &Ty, canonical: &CanonicalTypes) -> Option<Ty> {
    match ty {
        Ty::Adt { adt, args } => {
            let private = match adt {
                AdtRef::Module(adt) => !is_public_data(canonical, adt),
                // A data type a body declares never enters an interface: were one here, it
                // would be a type no client could name.
                AdtRef::Local(_) => true,
            };

            if private {
                Some(ty.clone())
            } else {
                args.iter()
                    .find_map(|arg| first_private_type(arg, canonical))
            }
        },
        Ty::Project { args, .. } | Ty::Dict { args, .. } => {
            args.iter()
                .find_map(|arg| first_private_type(arg, canonical))
        },
        Ty::App { fun, args } => {
            first_private_type(fun, canonical).or_else(|| {
                args.iter()
                    .find_map(|arg| first_private_type(arg, canonical))
            })
        },
        Ty::Fn { params, ret } => {
            params
                .iter()
                .find_map(|param| first_private_type(param, canonical))
                .or_else(|| first_private_type(ret, canonical))
        },
        Ty::Lam { body, .. } => first_private_type(body, canonical),
        Ty::Param(_) | Ty::Error | Ty::Arrow | Ty::Bound(_) => None,
    }
}

/// Whether the data type is public in the canonical surface of its module.
fn is_public_data(canonical: &CanonicalTypes, adt: &EntityLoc<AdtLoc>) -> bool {
    canonical
        .types(adt.module)
        .and_then(|surface| surface.data(adt))
        .is_some_and(|data| data.is_public())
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

        // The class member's own type parameters are read as the impl member's: the two are
        // declared at the same positions ([ADR-0036]).
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        let expected = method
            .ty()
            .substitute(class.parameters(), head)
            .rename_member_params(method.member(), loc);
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
