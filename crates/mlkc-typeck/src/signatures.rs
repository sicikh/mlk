//! The type surface of a module: the types its declarations write, resolved.
//!
//! The pass reads the item tree and the names the resolution produced, and never a body: a body
//! edit cannot change what a module shows, and what the module shows is not invalidated by one
//! ([ADR-0017]). A type a declaration writes is resolved like any path: through the imports of
//! the module, and over the closure of the check when it names a module ([ADR-0016]). A
//! declaration that does not write a type the first check needs is reported: a body is checked
//! on its own, and a signature cannot be inferred from another body yet.
//!
//! [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
//! [ADR-0017]: ../../docs/adr/0017-resolved-types.md

use mlkc_hir_def::{
    AdtLoc, AssocLoc, ClassLoc, EntityData, EntityLoc, FunctionLoc, ImplLoc, ItemLoc, ItemTree,
    Kind, MemberLoc, MemberOwner, Name, Namespace, PathData, Resolution, TypeParameterData,
    TypeRef, TypeVarId, TypeVarOwner,
    dump::TypePlace as DeclaredType,
    item_data::{ClassMember, ConstraintData, ImplMember, RequiredFormulaData},
};
use mlkc_hir_ty::{
    AssocEquation, AssocType, CheckDeps, ClassApplication, ClassMethodType, ClassType,
    ConstraintEquation, ConstructorType, DataTypes, FieldType, ImplType, ModuleTypes, RequiredType,
    Ty,
};

use crate::{
    diagnostic::{TypeDiag, TypeError, TypePlace},
    resolve::PathResolver,
};

/// Resolves the types a module's declarations write into its type surface.
///
/// The surface holds the type of every entity that has one, a function above all: the resolved
/// types of its parameters and of its result, as a [`Ty::Fn`]. A type a declaration does not
/// write, and a `_` where one is required, are reported and checked as the error type, so that
/// the bodies of the module still check.
///
/// A public function that writes no type is already reported by the lowering, which requires the
/// signature of a public function ([ADR-0004]); this pass does not report it again. What it
/// reports is what the first check requires of every declaration.
///
/// The deps carry the projects and the closure the paths of the surface walk, and the surfaces
/// of the modules an alias may come from. The type surfaces of other modules are not read here
/// otherwise: a written type names a data type, and the shape of a data type is the resolution's
/// and the kind checker's to read from the closure ([ADR-0041]).
///
/// [ADR-0004]: ../../docs/adr/0004-module-system.md
/// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
pub fn resolve_module_types(
    tree: &ItemTree,
    resolution: &Resolution,
    deps: &CheckDeps,
) -> (ModuleTypes, Vec<TypeDiag>) {
    let mut types = ModuleTypes::new();
    let mut diagnostics = Vec::new();
    let mut resolver = PathResolver::new(tree.module(), tree, resolution, deps);

    for (item, _) in tree.entities() {
        match tree.entity_data(item.clone()) {
            Some(EntityData::Function(data)) => {
                let Ok(function) = FunctionLoc::try_from(item.clone()) else {
                    continue;
                };

                let public = data.visibility.is_public();
                let mut parameter_kinds: Vec<Kind> = data
                    .type_parameters
                    .iter()
                    .map(|parameter| parameter.kind.clone())
                    .collect();

                // An `impl` argument's hidden parameter takes the kind of the class's first
                // parameter, and the class is read before the positions that use it are
                // ([ADR-0036] §8.2).
                //
                // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                impl_parameter_kinds(
                    &mut resolver,
                    &mut parameter_kinds,
                    &data.constraints.binders,
                );

                let mut params = Vec::new();

                for (index, param) in data.signature.params.iter().enumerate() {
                    let place = TypePlace::Declared {
                        item: item.clone(),
                        place: DeclaredType::Parameter(index),
                    };

                    match &param.ty {
                        Some(TypeRef::Infer) => {
                            diagnostics.push(TypeDiag::new(
                                TypeError::MissingType {
                                    function: function.clone(),
                                    parameter: Some(index),
                                },
                                place,
                            ));
                            params.push(Ty::Error);
                        },
                        Some(ty) => {
                            // A parameter of a function may be higher-kinded, and a type that
                            // applies it is checked against the kind the declaration wrote.
                            let (resolved, errors) = resolver.type_of_in(ty, &parameter_kinds);
                            diagnostics.extend(elsewhere(errors, &place));
                            params.push(resolved);
                        },
                        None => {
                            // A public function without a parameter type is the lowering's to
                            // report; the first check needs the type all the same.
                            if !public {
                                diagnostics.push(TypeDiag::new(
                                    TypeError::MissingType {
                                        function: function.clone(),
                                        parameter: Some(index),
                                    },
                                    place,
                                ));
                            }

                            params.push(Ty::Error);
                        },
                    }
                }

                let place = TypePlace::Declared {
                    item: item.clone(),
                    place: DeclaredType::Result,
                };
                let ret = match &data.signature.ret {
                    Some(TypeRef::Infer) => {
                        diagnostics.push(TypeDiag::new(
                            TypeError::MissingType {
                                function: function.clone(),
                                parameter: None,
                            },
                            place,
                        ));
                        Ty::Error
                    },
                    Some(ty) => {
                        let (resolved, errors) = resolver.type_of_in(ty, &parameter_kinds);
                        diagnostics.extend(elsewhere(errors, &place));
                        resolved
                    },
                    None => {
                        if !public {
                            diagnostics.push(TypeDiag::new(
                                TypeError::MissingType {
                                    function,
                                    parameter: None,
                                },
                                place,
                            ));
                        }

                        Ty::Error
                    },
                };

                let entity = EntityLoc {
                    module: tree.module(),
                    item: item.clone(),
                };

                types.insert(entity.clone(), Ty::function(params, ret));
                types.insert_parameter_kinds(entity.clone(), parameter_kinds.clone());

                let place = TypePlace::Entity(item.clone());
                let (constraints, names, equations) = constraint_applications(
                    &mut resolver,
                    &data.constraints,
                    &parameter_kinds,
                    &[],
                    &place,
                    &mut diagnostics,
                );

                if !constraints.is_empty() {
                    types.insert_constraint_names(entity.clone(), names);
                    types.insert_constraints(entity.clone(), constraints);
                }

                if !equations.is_empty() {
                    types.insert_constraint_equations(entity, equations);
                }
            },
            // A data type is not an entity with a type of its own: what a reader of it needs is
            // the shape of its constructors, its fields, and its labels ([ADR-0035], [ADR-0038]).
            //
            // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
            // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
            Some(EntityData::Adt(data)) => {
                let Ok(adt) = AdtLoc::try_from(item.clone()) else {
                    continue;
                };
                let entity = EntityLoc {
                    module: tree.module(),
                    item: adt,
                };
                let place = TypePlace::Entity(item.clone());
                let owner = EntityLoc::from(entity.clone());
                let parameters: Vec<Ty> = data
                    .parameters
                    .iter()
                    .enumerate()
                    .map(|(index, _)| {
                        Ty::Param(TypeVarId {
                            owner: TypeVarOwner::Entity(owner.clone()),
                            index: index as u32,
                        })
                    })
                    .collect();
                let parameter_kinds: Vec<Kind> = data
                    .parameters
                    .iter()
                    .map(|parameter| parameter.kind.clone())
                    .collect();

                let mut header = Vec::with_capacity(data.fields.len());

                for field in &data.fields {
                    let (ty, errors) = resolver.type_of_in(&field.ty, &parameter_kinds);
                    diagnostics.extend(elsewhere(errors, &place));
                    header.push(FieldType {
                        label: field.label.clone(),
                        ty,
                    });
                }

                let mut constructors = Vec::with_capacity(data.constructors.len());

                for constructor in &data.constructors {
                    let mut fields = Vec::with_capacity(constructor.fields.len());

                    for field in &constructor.fields {
                        let (ty, errors) = resolver.type_of_in(&field.ty, &parameter_kinds);
                        diagnostics.extend(elsewhere(errors, &place));
                        fields.push(FieldType {
                            label: field.label.clone(),
                            ty,
                        });
                    }

                    constructors.push(ConstructorType {
                        name: constructor.name.clone(),
                        visibility: constructor.visibility,
                        fields,
                        primary: constructor.primary,
                    });
                }

                types.insert_data(
                    entity.clone(),
                    DataTypes::new(
                        entity,
                        parameters,
                        header,
                        constructors,
                        data.open,
                        data.type_pattern,
                        data.visibility.is_public(),
                    )
                    .with_parameter_kinds(parameter_kinds),
                );
            },
            // A class is not a type: its surface is the parameter kinds a class application is
            // checked against, the superclass applications, the associated types and their
            // kinds, the methods with the fact that they have a default, and the `required`
            // formula ([ADR-0036], [ADR-0038]).
            //
            // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
            // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
            Some(EntityData::Class(data)) => {
                let Ok(class) = ClassLoc::try_from(item.clone()) else {
                    continue;
                };
                let entity = EntityLoc {
                    module: tree.module(),
                    item: class,
                };
                let place = TypePlace::Entity(item.clone());
                let (parameters, parameter_kinds) = parameters_of(
                    TypeVarOwner::Entity(EntityLoc::from(entity.clone())),
                    &data.parameters,
                );

                let mut superclasses = Vec::new();

                for superclass in &data.superclasses {
                    let (application, errors) =
                        resolver.class_application(superclass, &parameter_kinds, &[]);
                    diagnostics.extend(elsewhere(errors, &place));

                    if let Some(application) = application {
                        superclasses.push(application);
                    }
                }

                let mut associates = Vec::new();
                let mut methods = Vec::new();

                for member in &data.members {
                    let member_loc = MemberLoc::with_disambiguator(
                        MemberOwner::Class(entity.clone()),
                        member.name.clone(),
                        member.disambiguator,
                    );

                    match &member.data {
                        ClassMember::Assoc(assoc) => {
                            let (own_vars, own_kinds) = parameters_of(
                                TypeVarOwner::Member(member_loc.clone()),
                                &assoc.parameters,
                            );

                            let mut body = None;

                            if let Some(ty) = &assoc.ty {
                                let (resolved, errors) =
                                    resolver.type_of_member(ty, &parameter_kinds, &own_kinds);
                                diagnostics.extend(elsewhere(errors, &place));
                                body = Some(resolved);
                            }

                            let kind = body.as_ref().map_or(Kind::Type, |body| {
                                let (kind, errors) =
                                    resolver.kind_of(body, &parameter_kinds, &own_kinds);
                                diagnostics.extend(elsewhere(errors, &place));
                                kind
                            });

                            associates.push(AssocType::new(
                                EntityLoc {
                                    module: tree.module(),
                                    item: AssocLoc {
                                        class: entity.clone(),
                                        name: member.name.clone(),
                                        disambiguator: member.disambiguator,
                                    },
                                },
                                own_vars,
                                own_kinds,
                                body,
                                kind,
                            ));
                        },
                        ClassMember::Function(function) => {
                            let (_, mut own_kinds) = parameters_of(
                                TypeVarOwner::Member(member_loc.clone()),
                                &function.type_parameters,
                            );

                            impl_parameter_kinds(
                                &mut resolver,
                                &mut own_kinds,
                                &function.constraints.binders,
                            );

                            let (ty, found) = member_type(
                                &mut resolver,
                                &function.signature,
                                &parameter_kinds,
                                &own_kinds,
                                &member_loc,
                                &place,
                            );
                            diagnostics.extend(found);
                            types.insert_member(member_loc.clone(), ty.clone());
                            types.insert_member_parameter_kinds(
                                member_loc.clone(),
                                own_kinds.clone(),
                            );
                            // A class method crosses the ABI as the class declares it: every
                            // dictionary of the class holds functions of one shape ([ADR-0040]).
                            //
                            // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
                            types.insert_member_abi(member_loc.clone(), ty.clone());
                            methods.push(ClassMethodType::new(member_loc, ty, function.has_body));
                        },
                    }
                }

                let required = data.required.as_ref().map(required_type);

                if let Some(required) = &required {
                    check_required(required, &methods, &place, &mut diagnostics);
                }

                types.insert_class(
                    entity.clone(),
                    ClassType::new(
                        entity,
                        parameters,
                        parameter_kinds,
                        superclasses,
                        associates,
                        methods,
                        required,
                    ),
                );
            },
            // An impl is a dictionary for a head: its parameters, its context, the head every
            // goal is matched against, and the public equations an associated type reduces
            // through ([ADR-0036], [ADR-0038]).
            //
            // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
            // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
            Some(EntityData::Impl(data)) => {
                let Ok(implementation) = ImplLoc::try_from(item.clone()) else {
                    continue;
                };
                let entity = EntityLoc {
                    module: tree.module(),
                    item: implementation,
                };
                let place = TypePlace::Entity(item.clone());
                let (parameters, parameter_kinds) = parameters_of(
                    TypeVarOwner::Entity(EntityLoc::from(entity.clone())),
                    &data.parameters,
                );

                let mut constraints = Vec::new();
                let mut constraint_names = Vec::new();

                for binder in &data.constraints.binders {
                    let (application, errors) =
                        resolver.class_application(&binder.ty, &parameter_kinds, &[]);
                    diagnostics.extend(elsewhere(errors, &place));
                    constraint_names.push(binder.name.clone());

                    if let Some(application) = application {
                        constraints.push(application);
                    }
                }

                // The binder names are what a named entry of an alias resolves against.
                if !constraint_names.is_empty() {
                    types
                        .insert_constraint_names(EntityLoc::from(entity.clone()), constraint_names);
                }

                let head = data.head.as_ref().and_then(|head| {
                    let (application, errors) =
                        resolver.class_application(head, &parameter_kinds, &[]);
                    diagnostics.extend(elsewhere(errors, &place));
                    application
                });
                let head_class = head.as_ref().map(|head| head.class().clone());

                // A derived impl's context is the structural one of the data, and its per-type
                // binders are the exception of [ADR-0039]; every other impl keeps the subterm
                // condition of [ADR-0036].
                //
                // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
                // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
                if !data.derived
                    && let Some(head) = &head
                {
                    check_context_subterms(
                        &entity,
                        head,
                        &parameters,
                        &constraints,
                        &place,
                        &mut diagnostics,
                    );
                }

                let mut equations = Vec::new();

                if let mlkc_hir_def::item_data::ImplBodyData::Members(members) = &data.body {
                    for member in members {
                        let member_loc = MemberLoc::with_disambiguator(
                            MemberOwner::Impl(entity.clone()),
                            member.name.clone(),
                            member.disambiguator,
                        );

                        match &member.data {
                            ImplMember::Assoc(assoc) => {
                                let (own_vars, own_kinds) = parameters_of(
                                    TypeVarOwner::Member(member_loc.clone()),
                                    &assoc.parameters,
                                );

                                let Some(equation) = &assoc.ty else {
                                    continue;
                                };

                                let (ty, errors) =
                                    resolver.type_of_member(equation, &parameter_kinds, &own_kinds);
                                diagnostics.extend(elsewhere(errors, &place));

                                let Some(assoc) = head_class
                                    .as_ref()
                                    .and_then(|class| resolver.assoc_loc(class, &member.name))
                                else {
                                    continue;
                                };

                                equations.push(AssocEquation::new(assoc, own_vars, own_kinds, ty));
                            },
                            ImplMember::Function(function) => {
                                let (_, mut own_kinds) = parameters_of(
                                    TypeVarOwner::Member(member_loc.clone()),
                                    &function.type_parameters,
                                );

                                impl_parameter_kinds(
                                    &mut resolver,
                                    &mut own_kinds,
                                    &function.constraints.binders,
                                );

                                let (ty, found) = member_type(
                                    &mut resolver,
                                    &function.signature,
                                    &parameter_kinds,
                                    &own_kinds,
                                    &member_loc,
                                    &place,
                                );
                                diagnostics.extend(found);
                                types.insert_member(member_loc.clone(), ty);
                                types.insert_member_parameter_kinds(
                                    member_loc.clone(),
                                    own_kinds.clone(),
                                );

                                let (constraints, names, equations) = constraint_applications(
                                    &mut resolver,
                                    &function.constraints,
                                    &parameter_kinds,
                                    &own_kinds,
                                    &place,
                                    &mut diagnostics,
                                );

                                if !constraints.is_empty() {
                                    types.insert_member_constraint_names(member_loc.clone(), names);
                                    types
                                        .insert_member_constraints(member_loc.clone(), constraints);
                                }

                                if !equations.is_empty() {
                                    types.insert_member_constraint_equations(member_loc, equations);
                                }
                            },
                        }
                    }
                }

                types.insert_impl(
                    entity.clone(),
                    ImplType::new(
                        entity,
                        parameters,
                        parameter_kinds,
                        data.explicit,
                        constraints,
                        head,
                        equations,
                        data.visibility.is_public(),
                    ),
                );
            },
            // The language writes no constant yet; a type it writes resolves like any other.
            Some(EntityData::Const(data)) => {
                let place = TypePlace::Entity(item.clone());
                let ty = data.ty.as_ref().map_or(Ty::Error, |ty| {
                    let (resolved, errors) = resolver.type_of(ty);
                    diagnostics.extend(elsewhere(errors, &place));
                    resolved
                });

                types.insert(
                    EntityLoc {
                        module: tree.module(),
                        item: item.clone(),
                    },
                    ty,
                );
            },
            // An alias is transparent: it contributes no type of its own, and its body is
            // expanded once the entities of the module are read, so that it may name any of
            // them ([ADR-0041]).
            //
            // [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
            Some(EntityData::Alias(_)) => {},
            // An import stands for the entity its path names.
            _ => {},
        }
    }

    let (aliases, alias_errors) = resolver.resolve_aliases();

    for (alias, shape) in aliases {
        types.insert_alias(alias, shape);
    }

    for (alias, error) in alias_errors {
        diagnostics.push(TypeDiag::new(
            error,
            TypePlace::Entity(ItemLoc::Alias(alias.item)),
        ));
    }

    crate::aliases::resolve_aliases(tree, &mut resolver, deps, &mut types, &mut diagnostics);

    resolve_member_abis(tree, &mut types, deps);
    check_impls(tree, &types, deps, &mut diagnostics);

    (types, diagnostics)
}

/// Records the type every impl member crosses the ABI as when a dictionary holds it
/// ([ADR-0040]).
///
/// The type is the class's declared method type, with the class's own parameters, and not the
/// impl's instantiation of it: a dictionary of one class holds functions of one shape, so a
/// call through it has one shape whatever the impl is. The class may live in another module,
/// which is why the type is resolved here, where the class's surface is at hand, and stored in
/// the surface of the module that declares the impl.
///
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn resolve_member_abis(tree: &ItemTree, types: &mut ModuleTypes, deps: &CheckDeps) {
    let mut abis = Vec::new();

    for (item, _) in tree.entities() {
        let Some(EntityData::Impl(data)) = tree.entity_data(item.clone()) else {
            continue;
        };
        let Ok(implementation) = ImplLoc::try_from(item.clone()) else {
            continue;
        };
        let entity = EntityLoc {
            module: tree.module(),
            item: implementation,
        };
        let Some(head) = types.implementation(&entity).and_then(|shape| shape.head()) else {
            continue;
        };
        let Some(class) = class_shape(types, deps, head.class()) else {
            continue;
        };
        let mlkc_hir_def::item_data::ImplBodyData::Members(members) = &data.body else {
            continue;
        };

        for member in members {
            if !matches!(member.data, ImplMember::Function(_)) {
                continue;
            }

            let Some(method) = class
                .methods()
                .iter()
                .find(|method| method.member().name == member.name)
            else {
                continue;
            };

            let member_loc = MemberLoc::with_disambiguator(
                MemberOwner::Impl(entity.clone()),
                member.name.clone(),
                member.disambiguator,
            );

            abis.push((member_loc, method.ty().clone()));
        }
    }

    for (member, ty) in abis {
        types.insert_member_abi(member, ty);
    }
}

/// Checks every impl of the module against the class its head names ([ADR-0036]).
///
/// The members an impl provides are the class's members, and the types of the two agree once
/// the class's parameters are the head's arguments. A class with associated types is checked
/// for the presence of its equations here; whether an equation matches the member type is the
/// canonical-type pass's, which is not written yet.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_impls(
    tree: &ItemTree,
    types: &ModuleTypes,
    deps: &CheckDeps,
    diagnostics: &mut Vec<TypeDiag>,
) {
    for (item, _) in tree.entities() {
        let Some(EntityData::Impl(data)) = tree.entity_data(item.clone()) else {
            continue;
        };
        let Ok(implementation) = ImplLoc::try_from(item.clone()) else {
            continue;
        };
        let entity = EntityLoc {
            module: tree.module(),
            item: implementation.clone(),
        };
        let place = TypePlace::Entity(item.clone());

        // A derived impl's members are generated from the data declaration after the surface
        // is read; what it must provide is checked when its body is generated ([ADR-0039]).
        //
        // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
        if data.derived {
            continue;
        }

        let Some(shape) = types.implementation(&entity) else {
            continue;
        };
        let Some(head) = shape.head() else {
            continue;
        };
        let Some(class) = class_shape(types, deps, head.class()) else {
            continue;
        };
        let mlkc_hir_def::item_data::ImplBodyData::Members(members) = &data.body else {
            // An alias names a target, and the target's head is checked where the target is
            // declared; an alias adds no equations and no members of its own.
            continue;
        };

        let methods: Vec<&mlkc_hir_def::item_data::ImplMemberData> = members
            .iter()
            .filter(|member| matches!(member.data, ImplMember::Function(_)))
            .collect();
        let equations: Vec<&mlkc_hir_def::item_data::ImplMemberData> = members
            .iter()
            .filter(|member| matches!(member.data, ImplMember::Assoc(_)))
            .collect();

        for member in &methods {
            if !class
                .methods()
                .iter()
                .any(|method| method.member().name == member.name)
            {
                diagnostics.push(TypeDiag::new(
                    TypeError::ImplMemberNotInClass {
                        implementation: implementation.clone(),
                        member: member.name.clone(),
                    },
                    place.clone(),
                ));
            }
        }

        for method in class.methods() {
            let provided = methods
                .iter()
                .find(|member| member.name == method.member().name);

            let Some(provided) = provided else {
                if class.is_required(method.member()) {
                    diagnostics.push(TypeDiag::new(
                        TypeError::MissingImplMember {
                            implementation: implementation.clone(),
                            member: method.member().name.clone(),
                        },
                        place.clone(),
                    ));
                }

                continue;
            };

            // The type the class declares, with the class's parameters read as the head's
            // arguments and the class member's own parameters read as the impl member's. A class
            // with associated types is not compared here: its method types may mention
            // a projection, and reducing one is the canonical-type pass's work.
            if !class.associates().is_empty() {
                continue;
            }

            let member_loc = MemberLoc::with_disambiguator(
                MemberOwner::Impl(entity.clone()),
                provided.name.clone(),
                provided.disambiguator,
            );
            let expected = method
                .ty()
                .substitute(class.parameters(), head.args())
                .rename_member_params(method.member(), &member_loc);

            if let Some(found) = types.member(&member_loc)
                && found != &expected
            {
                diagnostics.push(TypeDiag::new(
                    TypeError::MemberTypeMismatch {
                        implementation: implementation.clone(),
                        member: provided.name.clone(),
                        expected,
                        found: found.clone(),
                    },
                    place.clone(),
                ));
            }
        }

        // The per-member check above reports the members an impl must provide on its own. A
        // disjunction is satisfied by any one of its alternatives, so the formula as a whole is
        // checked once here: only then is an impl that provides too few of its alternatives
        // reported, and only when no missing member already says so.
        let provided = |name: &Name| methods.iter().any(|member| member.name == *name);

        if !class.required_satisfied(&provided)
            && let Some(formula) = class.required()
        {
            diagnostics.push(TypeDiag::new(
                TypeError::UnsatisfiedRequired {
                    implementation: implementation.clone(),
                    formula: formula.clone(),
                },
                place.clone(),
            ));
        }

        for equation in &equations {
            let assoc = class
                .associates()
                .iter()
                .find(|assoc| assoc.assoc().item.name == equation.name);

            match assoc {
                None => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::ImplAssocNotInClass {
                            implementation: implementation.clone(),
                            assoc: equation.name.clone(),
                        },
                        place.clone(),
                    ))
                },
                Some(assoc) if assoc.body().is_some() => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::ImplEquationForAlias {
                            implementation: implementation.clone(),
                            assoc: equation.name.clone(),
                        },
                        place.clone(),
                    ));
                },
                Some(_) => {},
            }
        }

        for assoc in class.associates() {
            if assoc.body().is_none()
                && !equations
                    .iter()
                    .any(|equation| equation.name == assoc.assoc().item.name)
            {
                diagnostics.push(TypeDiag::new(
                    TypeError::MissingAssocEquation {
                        implementation: implementation.clone(),
                        assoc: assoc.assoc().item.name.clone(),
                    },
                    place.clone(),
                ));
            }
        }
    }
}

/// The shape of a class, of this module or of the module that declares it.
fn class_shape<'a>(
    types: &'a ModuleTypes,
    deps: &'a CheckDeps,
    class: &EntityLoc<ClassLoc>,
) -> Option<&'a ClassType> {
    if let Some(shape) = types.class(class) {
        return Some(shape);
    }

    deps.types(class.module)?.class(class)
}

/// The diagnostics of a written type, headed for the place it is written in.
///
/// A path of the surface that does not resolve was reported by the resolution of the module,
/// which walked the same paths over the same closure; the check reports the paths a resolution
/// does not read ([`crate::resolve`]).
fn elsewhere(errors: Vec<TypeError>, place: &TypePlace) -> Vec<TypeDiag> {
    errors
        .into_iter()
        .filter(|error| !matches!(error, TypeError::Unresolved { .. }))
        .map(|error| TypeDiag::new(error, place.clone()))
        .collect()
}

/// The parameters of an entity or of a member, as type variables and as kinds.
/// Reads the kind of every hidden parameter an `impl` binder declares ([ADR-0036] §8.2).
///
/// An `impl` argument is sugar for a hidden type parameter and a binder, and the hidden type is
/// the class's first parameter: its kind is the kind that parameter declares, which only the
/// resolved class can say. A binder written as a plain constraint has no hidden parameter, and
/// a class the resolver does not find leaves the kind the lowering wrote.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn impl_parameter_kinds(
    resolver: &mut PathResolver<'_>,
    kinds: &mut [Kind],
    binders: &[ConstraintData],
) {
    for binder in binders {
        let Some(index) = binder.implicit else {
            continue;
        };
        let TypeRef::Path(path) = &binder.ty else {
            continue;
        };
        let Some(name) = path.root.name().cloned() else {
            continue;
        };
        let root = PathData::ident(name, path.anchor.clone());
        let (entity, _) = resolver.entity_of(&root, Namespace::Class);
        let Some(entity) = entity else {
            continue;
        };
        let Ok(class) = ClassLoc::try_from(entity.item.clone()) else {
            continue;
        };
        let class = EntityLoc {
            module: entity.module,
            item: class,
        };
        let Some(found) = resolver.class_kinds(&class) else {
            continue;
        };
        let Some(kind) = found.first().cloned() else {
            continue;
        };

        if let Some(slot) = kinds.get_mut(index) {
            *slot = kind;
        }
    }
}

pub(crate) fn parameters_of(
    owner: TypeVarOwner,
    parameters: &[TypeParameterData],
) -> (Vec<Ty>, Vec<Kind>) {
    let variables = parameters
        .iter()
        .enumerate()
        .map(|(index, _)| {
            Ty::Param(TypeVarId {
                owner: owner.clone(),
                index: index as u32,
            })
        })
        .collect();
    let kinds = parameters
        .iter()
        .map(|parameter| parameter.kind.clone())
        .collect();

    (variables, kinds)
}

/// The class applications the constraints of a declaration bind, in the order they are written.
fn constraint_applications(
    resolver: &mut PathResolver,
    constraints: &mlkc_hir_def::item_data::ConstraintListData,
    outer: &[Kind],
    member: &[Kind],
    place: &TypePlace,
    diagnostics: &mut Vec<TypeDiag>,
) -> (
    Vec<mlkc_hir_ty::ClassApplication>,
    Vec<mlkc_hir_def::Name>,
    Vec<ConstraintEquation>,
) {
    let mut applications = Vec::new();
    let mut names = Vec::new();

    for binder in &constraints.binders {
        let (application, errors) = resolver.class_application(&binder.ty, outer, member);
        diagnostics.extend(elsewhere(errors, place));

        if let Some(application) = application {
            applications.push(application);
            names.push(binder.name.clone());
        }
    }

    let mut equations = Vec::new();

    for equation in &constraints.equations {
        let (lhs, errors) = resolver.type_of_member(&equation.lhs, outer, member);
        diagnostics.extend(elsewhere(errors, place));

        let Ty::Project { class, assoc, args } = lhs else {
            diagnostics.push(TypeDiag::new(
                TypeError::AscriptionNotAProjection,
                place.clone(),
            ));

            continue;
        };

        let Some(arity) = resolver.class_kinds(&class).map(|kinds| kinds.len()) else {
            continue;
        };

        if args.len() < arity {
            diagnostics.push(TypeDiag::new(
                TypeError::AscriptionNotAProjection,
                place.clone(),
            ));

            continue;
        }

        let (subject, own) = args.split_at(arity);
        let bound = applications
            .iter()
            .find(|application| application.class() == &class && application.args() == subject);

        let Some(subject) = bound else {
            diagnostics.push(TypeDiag::new(
                TypeError::AscribedGoalNotBound {
                    goal: ClassApplication::new(class, subject.to_vec()),
                },
                place.clone(),
            ));

            continue;
        };

        let (ty, errors) = resolver.type_of_member(&equation.rhs, outer, member);
        diagnostics.extend(elsewhere(errors, place));

        equations.push(ConstraintEquation::new(
            subject.clone(),
            assoc,
            Vec::new(),
            own.to_vec(),
            ty,
        ));
    }

    (applications, names, equations)
}

/// The type of a method of a class or of an impl, and what resolving it reported.
fn member_type(
    resolver: &mut PathResolver,
    signature: &mlkc_hir_def::item_data::Signature,
    outer: &[Kind],
    member_kinds: &[Kind],
    member: &MemberLoc,
    place: &TypePlace,
) -> (Ty, Vec<TypeDiag>) {
    let mut diagnostics = Vec::new();
    let mut params = Vec::with_capacity(signature.params.len());

    for (index, param) in signature.params.iter().enumerate() {
        match &param.ty {
            Some(TypeRef::Infer) | None => {
                diagnostics.push(TypeDiag::new(
                    TypeError::MissingMemberType {
                        member: member.clone(),
                        parameter: Some(index),
                    },
                    place.clone(),
                ));
                params.push(Ty::Error);
            },
            Some(ty) => {
                let (resolved, errors) = resolver.type_of_member(ty, outer, member_kinds);
                diagnostics.extend(elsewhere(errors, place));
                params.push(resolved);
            },
        }
    }

    let ret = match &signature.ret {
        Some(TypeRef::Infer) | None => {
            diagnostics.push(TypeDiag::new(
                TypeError::MissingMemberType {
                    member: member.clone(),
                    parameter: None,
                },
                place.clone(),
            ));
            Ty::Error
        },
        Some(ty) => {
            let (resolved, errors) = resolver.type_of_member(ty, outer, member_kinds);
            diagnostics.extend(elsewhere(errors, place));
            resolved
        },
    };

    (Ty::function(params, ret), diagnostics)
}

/// Checks that every context argument of an impl is no larger than its head ([ADR-0036]).
///
/// An argument of a context goal is a parameter of the impl or a proper subterm of an argument
/// of the head; the subterm order is what makes context reduction terminate. An explicit impl
/// may pass a free parameter unchanged, and that is the parameter case.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_context_subterms(
    implementation: &EntityLoc<ImplLoc>,
    head: &ClassApplication,
    parameters: &[Ty],
    constraints: &[ClassApplication],
    place: &TypePlace,
    diagnostics: &mut Vec<TypeDiag>,
) {
    for goal in constraints {
        let smaller = goal.args().iter().all(|arg| {
            parameters.contains(arg)
                || head
                    .args()
                    .iter()
                    .any(|head_arg| proper_subterm(arg, head_arg))
        });

        if !smaller {
            diagnostics.push(TypeDiag::new(
                TypeError::ContextNotSubterm {
                    implementation: implementation.item.clone(),
                    goal: goal.clone(),
                },
                place.clone(),
            ));
        }
    }
}

/// Whether `ty` occurs inside `within`, and is not the whole of it.
fn proper_subterm(ty: &Ty, within: &Ty) -> bool {
    match within {
        Ty::Adt { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. }
        | Ty::App { args, .. } => args.iter().any(|arg| arg == ty || proper_subterm(ty, arg)),
        Ty::Fn { params, ret } => {
            params
                .iter()
                .any(|param| param == ty || proper_subterm(ty, param))
                || proper_subterm(ty, ret)
        },
        Ty::Lam { body, .. } => **body == *ty || proper_subterm(ty, body),
        Ty::Param(_) | Ty::Error | Ty::Arrow | Ty::Bound(_) => false,
    }
}

/// Checks the names a `required` formula writes ([ADR-0036]).
///
/// A name is a member of the class, and a member with a body is what the formula may require:
/// a method without a body is required already, and naming it is redundant.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn check_required(
    formula: &RequiredType,
    methods: &[ClassMethodType],
    place: &TypePlace,
    diagnostics: &mut Vec<TypeDiag>,
) {
    match formula {
        RequiredType::Name(name) => {
            match methods.iter().find(|method| method.member().name == *name) {
                None => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::RequiredNotAMember { name: name.clone() },
                        place.clone(),
                    ))
                },
                Some(method) if !method.has_default() => {
                    diagnostics.push(TypeDiag::new(
                        TypeError::RedundantRequired { name: name.clone() },
                        place.clone(),
                    ))
                },
                Some(_) => {},
            }
        },
        RequiredType::And(left, right) | RequiredType::Or(left, right) => {
            check_required(left, methods, place, diagnostics);
            check_required(right, methods, place, diagnostics);
        },
    }
}

/// The `required` formula of a class, as the surface holds it.
fn required_type(formula: &RequiredFormulaData) -> RequiredType {
    match formula {
        RequiredFormulaData::Name(name) => RequiredType::Name(name.clone()),
        RequiredFormulaData::And(left, right) => {
            RequiredType::And(
                Box::new(required_type(left)),
                Box::new(required_type(right)),
            )
        },
        RequiredFormulaData::Or(left, right) => {
            RequiredType::Or(
                Box::new(required_type(left)),
                Box::new(required_type(right)),
            )
        },
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use mlkc_hir_def::{
        AdtLoc, ClassLoc, EntityLoc, ImplLoc, ItemLocLike, ItemTree, MemberLoc, MemberOwner,
        ModuleId, ModuleScope, Name, Prelude, ProjectGraph, ProjectId, Resolution, TypeVarId,
        TypeVarOwner,
    };
    use mlkc_hir_ty::{Builtins, CheckDeps, ClassApplication, Evidence, Ty, canonical_types};
    use mlkc_lower::lower_module;
    use mlkc_parser::parse;
    use mlkc_resolve::closure;
    use mlkc_syntax::ModuleRoot;
    use mlkc_vfs::{FileId, RelPathBuf};

    use super::{TypeError, resolve_module_types};
    use crate::{coherence::check_coherence, diagnostic::TypeDiag};

    /// The data types of the language, as a module of a test declares them.
    const BUILTINS: &str = "#[builtin]\npub data Int\n\n#[builtin]\npub data Unit\n\n#[builtin]\npub data String\n\n#[builtin]\npub data Bool\n";

    fn module(source: &str) -> ItemTree {
        let source = format!("{BUILTINS}\n{source}");
        let parsed = parse(&source);
        let root = parsed.tree::<ModuleRoot>();
        let relative = RelPathBuf::try_from("main.mlk").expect("a relative path");

        lower_module(
            ModuleId(FileId::from_raw(0)),
            &root,
            &Prelude::none(),
            &[ProjectId::new("std")],
            relative.as_path(),
        )
        .item_tree
    }

    fn entity(tree: &ItemTree, name: &str) -> EntityLoc {
        tree.entities()
            .find(|(item, _)| item.name() == Some(&Name::new(name)))
            .map(|(item, _)| {
                EntityLoc {
                    module: tree.module(),
                    item,
                }
            })
            .expect("the entity to be declared")
    }

    fn adt(tree: &ItemTree, name: &str) -> EntityLoc<AdtLoc> {
        let entity = entity(tree, name);

        EntityLoc {
            module: entity.module,
            item: AdtLoc::try_from(entity.item).expect("a data type"),
        }
    }

    /// The resolution and the deps of a module of a test: the names of the module are its own,
    /// and the closure is the one of its surface.
    fn world(tree: &ItemTree) -> (Resolution, CheckDeps) {
        let graph = Arc::new(ProjectGraph::default());
        let closure = closure::of(tree.module(), tree, &graph, &BTreeMap::new(), &mut |_| None);
        let resolution = Resolution::new(Arc::new(ModuleScope::default()), BTreeMap::new());
        let builtins = Builtins::new(
            adt(tree, "Int"),
            adt(tree, "Unit"),
            adt(tree, "String"),
            adt(tree, "Bool"),
        );
        let deps = CheckDeps::new(builtins)
            .with_graph(graph)
            .with_closure(closure);

        (resolution, deps)
    }

    #[test]
    fn a_written_signature_resolves_into_the_types_of_its_function() {
        let tree = module("fun id(x: Int): Int = x\nfun pair(x: Int, y: Bool): Int = x\n");
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let int = Ty::adt(adt(&tree, "Int"));
        let boolean = Ty::adt(adt(&tree, "Bool"));

        assert_eq!(
            types.get(&entity(&tree, "id")),
            Some(&Ty::function(vec![int.clone()], int.clone())),
        );
        assert_eq!(
            types.get(&entity(&tree, "pair")),
            Some(&Ty::function(vec![int.clone(), boolean], int)),
        );
        assert_eq!(types.len(), 2);
    }

    fn class_of(tree: &ItemTree, name: &str) -> EntityLoc<ClassLoc> {
        let entity = entity(tree, name);

        EntityLoc {
            module: entity.module,
            item: ClassLoc::try_from(entity.item).expect("a class"),
        }
    }

    fn impl_of(tree: &ItemTree, name: &str) -> EntityLoc<ImplLoc> {
        let entity = entity(tree, name);

        EntityLoc {
            module: entity.module,
            item: ImplLoc::try_from(entity.item).expect("an impl"),
        }
    }

    #[test]
    fn a_class_surface_holds_its_parameters_superclasses_and_members() {
        let tree = module(
            "pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\nend\n\n\
             pub class Ord[a] : Eq[a] =\n    fun compare(x: a, y: a): Int\nend\n\n\
             pub class Index[Collection, Key] =\n    type Output\n    \
             fun get(collection: Collection, key: Key): Index::Output[Collection, Key]\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let eq = class_of(&tree, "Eq");
        let ord = class_of(&tree, "Ord");
        let index = class_of(&tree, "Index");

        let eq_shape = types.class(&eq).expect("the shape of `Eq`");
        assert_eq!(eq_shape.parameter_kinds(), &[mlkc_hir_def::Kind::Type]);
        assert_eq!(eq_shape.methods().len(), 1);

        let eq_member = MemberLoc::new(MemberOwner::Class(eq.clone()), Name::new("eq"));
        assert_eq!(
            types.member(&eq_member),
            Some(&Ty::function(
                vec![
                    Ty::Param(TypeVarId {
                        owner: TypeVarOwner::Entity(EntityLoc::from(eq.clone())),
                        index: 0,
                    }),
                    Ty::Param(TypeVarId {
                        owner: TypeVarOwner::Entity(EntityLoc::from(eq.clone())),
                        index: 0,
                    }),
                ],
                Ty::adt(adt(&tree, "Bool")),
            )),
        );
        assert!(!eq_shape.methods()[0].has_default());

        let ord_shape = types.class(&ord).expect("the shape of `Ord`");
        assert_eq!(ord_shape.superclasses().len(), 1);
        assert_eq!(ord_shape.superclasses()[0].class(), &eq);

        let index_shape = types.class(&index).expect("the shape of `Index`");
        assert_eq!(index_shape.parameter_kinds().len(), 2);
        assert_eq!(index_shape.associates().len(), 1);

        let output = index_shape.associates()[0].assoc();
        assert_eq!(output.item.name, Name::new("Output"));
        assert!(index_shape.associates()[0].body().is_none());

        let get = MemberLoc::new(MemberOwner::Class(index.clone()), Name::new("get"));
        let Some(Ty::Fn { ret, .. }) = types.member(&get) else {
            panic!("the type of `get` is a function");
        };
        assert_eq!(ret.as_ref(), &Ty::Project {
            class: index,
            assoc: output.clone(),
            args: vec![
                Ty::Param(TypeVarId {
                    owner: TypeVarOwner::Entity(EntityLoc::from(class_of(&tree, "Index"))),
                    index: 0,
                }),
                Ty::Param(TypeVarId {
                    owner: TypeVarOwner::Entity(EntityLoc::from(class_of(&tree, "Index"))),
                    index: 1,
                }),
            ],
        },);
    }

    #[test]
    fn an_impl_surface_holds_its_head_context_and_equations() {
        let tree = module(
            "pub class Index[Collection, Key] =\n    type Output\n    \
             fun get(collection: Collection, key: Key): Index::Output[Collection, Key]\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub impl index-list[a] : Index[List[a], Int] =\n    type Output = a\n    \
             fun get(xs: List[a], i: Int): a = xs\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let class = class_of(&tree, "Index");
        let implementation = impl_of(&tree, "index-list");
        let shape = types
            .implementation(&implementation)
            .expect("the shape of `index-list`");

        assert!(shape.is_public());
        assert!(!shape.is_explicit());
        assert_eq!(shape.parameter_kinds(), &[mlkc_hir_def::Kind::Type]);

        let head = shape.head().expect("a head");
        assert_eq!(head.class(), &class);
        assert_eq!(head.args()[0], Ty::Adt {
            adt: adt(&tree, "List").into(),
            args: vec![Ty::Param(TypeVarId {
                owner: TypeVarOwner::Entity(EntityLoc::from(implementation.clone())),
                index: 0,
            })],
        },);
        assert_eq!(head.args()[1], Ty::adt(adt(&tree, "Int")));

        assert_eq!(shape.equations().len(), 1);
        let equation = &shape.equations()[0];
        assert_eq!(equation.assoc().item.name, Name::new("Output"));
        assert_eq!(
            equation.ty(),
            &Ty::Param(TypeVarId {
                owner: TypeVarOwner::Entity(EntityLoc::from(implementation)),
                index: 0,
            }),
        );
    }

    #[test]
    fn a_projection_reduces_through_the_impl_of_its_head() {
        let tree = module(
            "pub class Index[Collection, Key] =\n    type Output\n    \
             fun get(collection: Collection, key: Key): Index::Output[Collection, Key]\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub impl index-list[a] : Index[List[a], Int] =\n    type Output = a\n    \
             fun get(xs: List[a], i: Int): a = xs\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let class = class_of(&tree, "Index");
        let assoc = types
            .class(&class)
            .expect("the shape of `Index`")
            .associates()[0]
            .assoc()
            .clone();
        let int = Ty::adt(adt(&tree, "Int"));
        let list_int = Ty::Adt {
            adt: adt(&tree, "List").into(),
            args: vec![int.clone()],
        };
        let projection = Ty::Project {
            class,
            assoc,
            args: vec![list_int, int.clone()],
        };

        let mut surfaces = BTreeMap::new();
        surfaces.insert(tree.module(), Arc::new(types));
        let canonical = canonical_types(surfaces);

        assert_eq!(
            canonical.normalize(&projection),
            int,
            "`Index::Output[List[Int], Int]` is `Int`",
        );
    }

    #[test]
    fn a_class_alias_reduces_to_its_body() {
        let tree = module("pub class Named[a] =\n    type Item = Int\nend\n");
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let class = class_of(&tree, "Named");
        let assoc = types
            .class(&class)
            .expect("the shape of `Named`")
            .associates()[0]
            .assoc()
            .clone();
        let projection = Ty::Project {
            class,
            assoc,
            args: vec![Ty::adt(adt(&tree, "Int"))],
        };

        let mut surfaces = BTreeMap::new();
        surfaces.insert(tree.module(), Arc::new(types));
        let canonical = canonical_types(surfaces);

        assert_eq!(canonical.normalize(&projection), Ty::adt(adt(&tree, "Int")));
    }

    /// The canonical types of one module of a test, and the coherence of its impl table.
    fn coherence_of(source: &str) -> Vec<crate::coherence::CoherenceDiag> {
        let tree = module(source);
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let mut surfaces = BTreeMap::new();
        surfaces.insert(tree.module(), Arc::new(types));

        check_coherence(&canonical_types(surfaces))
    }

    #[test]
    fn two_impls_of_an_associated_type_class_may_not_overlap() {
        let found = coherence_of(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub impl index-list[a] : Index[List[a], Int] =\n    type Output = a\nend\n\n\
             pub impl index-list-again[b] : Index[List[b], Int] =\n    type Output = b\nend\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::OverlappingImpls { .. }
        ));
    }

    #[test]
    fn a_searched_impl_covers_its_parameters() {
        let found = coherence_of(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub impl index-free[a] : Index[a, Int] =\n    type Output = Int\nend\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::UncoveredImplParameter { parameter: 0, .. }
        ));
    }

    #[test]
    fn an_associated_type_class_takes_no_explicit_impl() {
        let found = coherence_of(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub explicit impl index-all[a] : Index[a, Int] =\n    type Output = a\nend\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::ExplicitImplWithAssociatedTypes { .. }
        ));
    }

    #[test]
    fn a_class_may_not_be_its_own_superclass() {
        let found = coherence_of("pub class A[a] : A[a] =\nend\n");

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::SuperclassCycle { .. }
        ));
    }

    #[test]
    fn a_public_impl_mentions_only_public_types() {
        let found = coherence_of(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             data Secret = Secret\n\n\
             pub impl show-secret : Show[Secret] =\n    \
             fun show(x: Secret): String = \"secret\"\nend\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::PrivateTypeInPublicImpl { .. }
        ));
    }

    #[test]
    fn a_private_impl_with_equations_needs_a_sealed_head() {
        let found = coherence_of(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             pub data Color = Red | Green\n\n\
             impl color-index : Index[Color, Int] =\n    type Output = Int\nend\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::UnsealedPrivateImpl { .. }
        ));
    }

    #[test]
    fn a_private_impl_over_a_private_type_is_sealed() {
        let found = coherence_of(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             data Secret = Secret\n\n\
             impl secret-index : Index[Secret, Int] =\n    type Output = Int\nend\n",
        );

        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn an_alias_resolves_the_entry_it_names() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red | Green\n\n\
             pub impl show-color : Show[Color] =\n    \
             fun show(x: Color): String = \"color\"\nend\n\n\
             pub explicit impl show-any[a]{show-a : Show[a]} : Show[a] =\n    \
             fun show(x: a): String = show-a::show(x)\nend\n\n\
             impl show-color-any : Show[Color] = show-any[Color]{show-color}\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let alias = impl_of(&tree, "show-color-any");
        let shape = types.implementation(&alias).expect("the alias");
        let Some(Evidence::Impl {
            implementation,
            goal,
            context,
            superclasses,
        }) = shape.alias().map(mlkc_hir_ty::AliasTarget::dictionary)
        else {
            panic!("the alias to hold a dictionary");
        };

        assert_eq!(implementation, &impl_of(&tree, "show-any"));
        assert_eq!(
            goal,
            &ClassApplication::new(class_of(&tree, "Show"), vec![Ty::adt(adt(&tree, "Color"))])
        );
        assert_eq!(context.len(), 1);
        assert!(matches!(
            &context[0],
            Evidence::Impl { implementation, .. }
                if implementation == &impl_of(&tree, "show-color")
        ));
        assert!(superclasses.is_empty());
    }

    #[test]
    fn a_named_entry_of_an_alias_fills_the_binder_it_names() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\nend\n\n\
             pub data Color = Red | Green\n\n\
             pub impl show-color : Show[Color] =\n    \
             fun show(x: Color): String = \"color\"\nend\n\n\
             pub impl eq-color : Eq[Color] =\n    \
             fun eq(x: Color, y: Color): Bool = true\nend\n\n\
             pub explicit impl pair-any[a]{show-a : Show[a], eq-a : Eq[a]} : Show[a] =\n    \
             fun show(x: a): String = show-a::show(x)\nend\n\n\
             impl show-color-any : Show[Color] =\n    \
             pair-any[Color]{eq-a = eq-color, show-a = show-color}\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let alias = impl_of(&tree, "show-color-any");
        let Some(Evidence::Impl { context, .. }) = types
            .implementation(&alias)
            .and_then(|shape| shape.alias())
            .map(mlkc_hir_ty::AliasTarget::dictionary)
        else {
            panic!("the alias to hold a dictionary");
        };

        assert_eq!(context.len(), 2);
        assert!(matches!(
            &context[0],
            Evidence::Impl { implementation, .. }
                if implementation == &impl_of(&tree, "show-color")
        ));
        assert!(matches!(
            &context[1],
            Evidence::Impl { implementation, .. }
                if implementation == &impl_of(&tree, "eq-color")
        ));
    }

    #[test]
    fn a_public_alias_of_a_searched_impl_is_reported() {
        let found = coherence_of(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red\n\n\
             pub impl show-color : Show[Color] =\n    \
             fun show(x: Color): String = \"color\"\nend\n\n\
             pub impl show-color-again : Show[Color] = show-color\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::AliasOfSearchedImpl { .. }
        ));
    }

    #[test]
    fn a_private_alias_of_a_public_impl_is_a_layer() {
        let found = coherence_of(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red\n\n\
             pub impl show-color : Show[Color] =\n    \
             fun show(x: Color): String = \"color\"\nend\n\n\
             impl show-color-here : Show[Color] = show-color\n",
        );

        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_private_alias_of_a_private_impl_is_a_duplicate() {
        let found = coherence_of(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red\n\n\
             impl show-color : Show[Color] =\n    \
             fun show(x: Color): String = \"color\"\nend\n\n\
             impl show-color-here : Show[Color] = show-color\n",
        );

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(
            found[0].diag().error(),
            TypeError::AliasOfPrivateImpl { .. }
        ));
    }

    #[test]
    fn an_alias_entry_with_a_surplus_dictionary_is_reported() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red | Green\n\n\
             pub impl show-color : Show[Color] =\n    \
             fun show(x: Color): String = \"color\"\nend\n\n\
             pub explicit impl show-one[a]{show-a : Show[a]} : Show[a] =\n    \
             fun show(x: a): String = show-a::show(x)\nend\n\n\
             impl show-color-any : Show[Color] =\n    \
             show-one[Color]{show-color, show-color}\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(diagnostic.error(), TypeError::AliasEntrySurplus { .. })
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn an_impl_type_outside_a_parameter_is_reported() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Box = Box(value: impl Show)\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| matches!(diagnostic.error(), TypeError::ImplTypeHere)),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn an_alias_entry_must_determine_the_target_parameters() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data Color = Red | Green\n\n\
             pub explicit impl show-one[a] : Show[Color] =\n    \
             fun show(x: Color): String = \"one\"\nend\n\n\
             impl alias-one : Show[Color] = show-one\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(diagnostic.error(), TypeError::AliasTargetNotDetermined {
                    parameter: 0,
                    ..
                })
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn an_ascription_is_stored_against_the_binder_it_names() {
        let tree = module(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             pub fun through[i]{index : Index[i, Int], Index::Output[i, Int] = Int}(x: i): Int = 0\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let through = entity(&tree, "through");
        let equations = types
            .constraint_equations(&through)
            .expect("the equation of `through`");

        assert_eq!(equations.len(), 1);
        assert_eq!(equations[0].subject().class(), &class_of(&tree, "Index"));
        assert_eq!(equations[0].own(), &[] as &[Ty]);
        assert_eq!(equations[0].ty(), &Ty::adt(adt(&tree, "Int")));
    }

    #[test]
    fn an_ascription_about_no_binder_is_reported() {
        let tree = module(
            "pub class Index[Collection, Key] =\n    type Output\nend\n\n\
             pub fun through[i]{index : Index[i, Int], Index::Output[Bool, Int] = Int}(x: i): Int = 0\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::AscribedGoalNotBound { .. }
        ));
    }

    #[test]
    fn a_required_formula_names_the_members_of_the_class() {
        let tree = module(
            "pub class Eq[a] =\n    required eq\n    fun eq(x: a, y: a): Bool\n    fun neq(x: a, y: a): Bool = eq(x, y) == false\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::RedundantRequired { .. }
        ));
    }

    #[test]
    fn a_required_formula_naming_no_member_is_reported() {
        let tree =
            module("pub class Eq[a] =\n    required missing\n    fun eq(x: a, y: a): Bool\nend\n");
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::RequiredNotAMember { .. }
        ));
    }

    #[test]
    fn a_generic_member_is_compared_by_the_positions_of_its_parameters() {
        let tree = module(
            "pub class Pair[a] =\n    fun map[b](x: a, f: b): b\nend\n\n\
             pub impl pair-int : Pair[Int] =\n    fun map[b](x: Int, f: b): b = f\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_generic_member_of_another_type_is_reported() {
        let tree = module(
            "pub class Pair[a] =\n    fun map[b](x: a, f: b): b\nend\n\n\
             pub impl pair-int : Pair[Int] =\n    fun map[b](x: Int, f: b): Int = x\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::MemberTypeMismatch { .. }
        ));
    }

    #[test]
    fn a_deriving_clause_declares_a_named_impl() {
        let tree = module(
            "pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\nend\n\n\
             pub data Box[a] (value: a)\n    deriving box-eq : Eq {eq-a : Eq[a]}\n",
        );
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let class = class_of(&tree, "Eq");
        let implementation = impl_of(&tree, "box-eq");
        let shape = types
            .implementation(&implementation)
            .expect("the shape of the derived impl");

        assert!(shape.is_public());
        assert!(!shape.is_explicit());
        assert_eq!(shape.parameter_kinds().len(), 1);

        let head = shape.head().expect("a head");
        assert_eq!(head.class(), &class);
        assert_eq!(head.args()[0], Ty::Adt {
            adt: adt(&tree, "Box").into(),
            args: vec![Ty::Param(TypeVarId {
                owner: TypeVarOwner::Entity(EntityLoc::from(implementation)),
                index: 0,
            })],
        },);

        assert_eq!(shape.constraints().len(), 1);
        assert_eq!(shape.constraints()[0].class(), &class);
    }

    #[test]
    fn an_impl_must_provide_the_members_the_class_requires() {
        let tree = module(
            "pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\nend\n\n\
             pub data Color = Red | Green | Blue\n\n\
             pub impl empty : Eq[Color] =\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(
            diagnostics.iter().any(|diagnostic| {
                matches!(
                    diagnostic.error(),
                    TypeError::MissingImplMember { member, .. } if member == &Name::new("eq")
                )
            }),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_context_argument_is_no_larger_than_the_head() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub impl show-list[a]{s : Show[List[a]]} : Show[List[a]] =\n    \
             fun show(x: List[a]): String = \"list\"\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::ContextNotSubterm { .. }
        ));
    }

    #[test]
    fn a_context_argument_under_the_head_is_allowed() {
        let tree = module(
            "pub class Show[a] =\n    fun show(x: a): String\nend\n\n\
             pub data List[a] = Nil | Cons(head: a, tail: List[a])\n\n\
             pub impl show-list[a]{s : Show[a]} : Show[List[a]] =\n    \
             fun show(x: List[a]): String = \"list\"\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn an_impl_satisfies_one_alternative_of_the_required_formula() {
        let tree = module(
            "pub class Eq[a] =\n    required (eq | neq)\n    \
             fun eq(x: a, y: a): Bool = neq(x, y) == false\n    \
             fun neq(x: a, y: a): Bool = eq(x, y) == false\nend\n\n\
             pub data Color = Red | Green | Blue\n\n\
             pub impl color-eq : Eq[Color] =\n    \
             fun eq(x: Color, y: Color): Bool = true\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn an_impl_that_satisfies_no_alternative_is_reported() {
        let tree = module(
            "pub class Eq[a] =\n    required (eq | neq)\n    \
             fun eq(x: a, y: a): Bool = neq(x, y) == false\n    \
             fun neq(x: a, y: a): Bool = eq(x, y) == false\nend\n\n\
             pub data Color = Red | Green | Blue\n\n\
             pub impl empty : Eq[Color] =\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::UnsatisfiedRequired { .. }
        ));
    }

    #[test]
    fn an_impl_member_has_the_type_the_class_declares() {
        let tree = module(
            "pub class Eq[a] =\n    fun eq(x: a, y: a): Bool\nend\n\n\
             pub data Color = Red | Green | Blue\n\n\
             pub impl color-eq : Eq[Color] =\n    \
             fun eq(x: Int, y: Int): Bool = true\nend\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        let int = Ty::adt(adt(&tree, "Int"));
        let color = Ty::adt(adt(&tree, "Color"));

        assert!(
            diagnostics.iter().any(|diagnostic| matches!(
                diagnostic.error(),
                TypeError::MemberTypeMismatch { expected, found, .. }
                    if expected == &Ty::function(vec![color.clone(), color.clone()], Ty::adt(adt(&tree, "Bool")))
                        && found == &Ty::function(vec![int.clone(), int.clone()], Ty::adt(adt(&tree, "Bool")))
            )),
            "{diagnostics:?}",
        );
    }

    fn _diagnostics_are_quiet(diagnostics: &[TypeDiag]) {
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_private_signature_that_is_not_written_is_reported() {
        let tree = module("fun f(x): Int = x\nfun g(x: Int) = x\n");
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert_eq!(diagnostics.len(), 2);

        // The types are still there, with the error type where nothing was written.
        assert_eq!(
            types.get(&entity(&tree, "f")),
            Some(&Ty::function(vec![Ty::Error], Ty::adt(adt(&tree, "Int")))),
        );
        assert_eq!(
            types.get(&entity(&tree, "g")),
            Some(&Ty::function(vec![Ty::adt(adt(&tree, "Int"))], Ty::Error)),
        );

        assert!(matches!(diagnostics[0].error(), TypeError::MissingType {
            parameter: Some(0),
            ..
        }));
        assert!(matches!(diagnostics[1].error(), TypeError::MissingType {
            parameter: None,
            ..
        }));
    }

    #[test]
    fn an_inferred_type_in_a_signature_is_reported() {
        let tree = module("fun f(x: ?): Int = x\n");
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert_eq!(diagnostics.len(), 1);
        assert!(matches!(diagnostics[0].error(), TypeError::MissingType {
            parameter: Some(0),
            ..
        }));
        assert_eq!(
            types.get(&entity(&tree, "f")),
            Some(&Ty::function(vec![Ty::Error], Ty::adt(adt(&tree, "Int")))),
        );
    }

    #[test]
    fn a_public_function_is_the_lowerings_to_report() {
        // The lowering requires a signature of a public function ([ADR-0004]); the check does
        // not report the same mistake a second time.
        let tree = module("pub fun f(x: Int) = x\n");
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_data_type_is_applied_to_the_arguments_it_declares() {
        let tree = module("data Pair[a, b] (fst: a, snd: b)\nfun f(x: Pair[Int, Bool]): Int = x\n");
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let pair = adt(&tree, "Pair");
        let int = Ty::adt(adt(&tree, "Int"));
        let boolean = Ty::adt(adt(&tree, "Bool"));

        assert_eq!(
            types.get(&entity(&tree, "f")),
            Some(&Ty::function(
                vec![Ty::Adt {
                    adt: pair.into(),
                    args: vec![int.clone(), boolean],
                }],
                int,
            )),
        );
    }

    #[test]
    fn a_partial_application_is_a_constructor_of_the_rest() {
        let tree = module(
            "data Pair[a, b] (fst: a, snd: b)\n\
             data Wrap[f : Type -> Type] (value: f[Int])\n\
             fun f(x: Wrap[Pair[Int]]): Int = 1\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn an_application_of_too_many_arguments_is_reported() {
        let tree = module(
            "data Pair[a, b] (fst: a, snd: b)\n\
             fun f(x: Pair[Int, Bool, Int]): Int = x\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(diagnostics[0].error(), TypeError::TypeArity {
            expected: 2,
            found: 3,
            ..
        }));
    }

    #[test]
    fn an_argument_of_the_wrong_kind_is_reported() {
        let tree = module("data Box[f : Type -> Type] (value: f)\n");
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(
            diagnostics[0].error(),
            TypeError::KindMismatch { .. }
        ));
    }

    #[test]
    fn a_type_lambda_is_an_argument_of_an_arrow_kind() {
        let tree = module(
            "data Pair[a, b] (fst: a, snd: b)\n\
             data Wrap[f : Type -> Type] (value: f[Int])\n\
             fun f(x: Wrap[fn[t] => Pair[t, Int]]): Int = 1\n",
        );
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_placeholder_may_not_stand_in_a_signature() {
        let tree = module("data Box = Box(?)\n");
        let (resolution, deps) = world(&tree);
        let (_, diagnostics) = resolve_module_types(&tree, &resolution, &deps);

        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(matches!(diagnostics[0].error(), TypeError::InferenceHere));
    }

    #[test]
    fn a_parameter_of_an_arrow_kind_is_applied() {
        let tree = module("data Box[f : Type -> Type] (value: f[Int])\n");
        let (resolution, deps) = world(&tree);
        let (types, diagnostics) = resolve_module_types(&tree, &resolution, &deps);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let box_ = adt(&tree, "Box");
        let param = Ty::Param(TypeVarId {
            owner: TypeVarOwner::Entity(EntityLoc::from(box_.clone())),
            index: 0,
        });
        let shape = types.data(&box_).expect("the shape of the data type");

        assert_eq!(shape.constructors()[0].fields[0].ty, Ty::App {
            fun: Box::new(param),
            args: vec![Ty::adt(adt(&tree, "Int"))],
        },);
    }
}
