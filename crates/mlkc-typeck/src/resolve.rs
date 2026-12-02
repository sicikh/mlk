//! Resolving a written path or type into the entity or the type it denotes.
//!
//! The names of a path are read where the module wrote them: an entity of the module, an entry
//! of its import table, or a type variable of the containing entity. What goes beyond the module
//! is walked with the walk of [ADR-0016] over the closure the stage was handed --- the
//! interfaces of the modules the paths reach, and the indexes of their projects --- so a path
//! may name a module of the project, a module of another project, or a name a module re-exports,
//! and a name after a module is read inside it.
//!
//! A path of the *surface* of a module that does not resolve was reported by the resolution of
//! the module, which walked the same paths. A path of a *body* is walked by the resolver with
//! [`Walk::entity_of`]: what a name denotes is the resolver's to find, and what the check makes
//! of the answer --- a type, and the check's own words for a name that denotes nothing --- is
//! this module's.
//!
//! [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md

use mlkc_hir_def::{
    AdtLoc, ConstructorLoc, EntityLoc, Interface, ItemLocLike, ItemTree, LocalTarget, ModuleId,
    Name, Namespace, PathAnchor, PathData, PatternMember, ProjectId, Resolution, ResolveError,
    SelectorLoc, Target, TypePatternLoc, TypeRef, ValueMember, Walk,
};
use mlkc_hir_ty::{CheckDeps, DataTypes, Ty};

use crate::diagnostic::TypeError;

/// The type a written type denotes, and what could not be resolved.
pub(crate) type ResolvedType = (Ty, Vec<TypeError>);

/// The entity a path denotes, and what could not be resolved.
pub(crate) type ResolvedEntity = (Option<EntityLoc>, Vec<TypeError>);

/// What a path written where a value belongs denotes, and what could not be resolved.
pub(crate) type ResolvedValue = (Option<ValueMember>, Vec<TypeError>);

/// What a path written where a pattern belongs denotes, and what could not be resolved.
pub(crate) type ResolvedPattern = (Option<PatternMember>, Vec<TypeError>);

/// What resolves the paths of one module for the check.
///
/// The anchors of a path and the walk over the closure are the resolver's: [`Walk::entity_of`]
/// answers the same for the check and for the MIR lowering. What this type adds is the check's
/// half --- a written type read as a [`Ty`], and the check's words for what a path denotes
/// ([`entity_of`](Self::entity_of)).
pub(crate) struct PathResolver<'a> {
    /// The module whose paths are resolved.
    module: ModuleId,
    /// The surface of the module the paths belong to.
    tree: &'a ItemTree,
    /// What each name of the module denotes, and what each import resolved to.
    resolution: &'a Resolution,
    /// The walk over the closure the driver gathered for this stage.
    walk: Walk<'a>,
    /// What the check reads of the rest of the project.
    deps: &'a CheckDeps,
}

impl<'a> PathResolver<'a> {
    /// A resolver of the paths of `module`, over what the resolution and the deps hold.
    pub(crate) fn new(
        module: ModuleId,
        tree: &'a ItemTree,
        resolution: &'a Resolution,
        deps: &'a CheckDeps,
    ) -> Self {
        Self {
            module,
            tree,
            resolution,
            walk: Walk::of(deps.graph(), deps.closure()),
            deps,
        }
    }

    /// The type a written type denotes.
    pub(crate) fn type_of(&mut self, ty: &TypeRef) -> ResolvedType {
        match ty {
            // A mistake is the parser's and the lowering's to report; the type of it is the
            // error type, which absorbs whatever it meets. `_` is a type to infer, and a
            // signature has nowhere to infer it from yet.
            TypeRef::Missing | TypeRef::Infer => (Ty::Error, Vec::new()),
            TypeRef::Path(path) => self.type_of_path(path),
            TypeRef::Fn { params, ret } => {
                let mut errors = Vec::new();
                let mut resolved = Vec::with_capacity(params.len());

                for param in params {
                    let (ty, mut found) = self.type_of(param);
                    resolved.push(ty);
                    errors.append(&mut found);
                }

                let (ret, mut found) = self.type_of(ret);
                errors.append(&mut found);

                (
                    Ty::Fn {
                        params: resolved,
                        ret: Box::new(ret),
                    },
                    errors,
                )
            },
        }
    }

    /// The entity a path denotes in `namespace`.
    ///
    /// A path whose names a body binds is not resolved here: the check knows the bindings of the
    /// body it is checking, and the resolver does not.
    pub(crate) fn entity_of(&mut self, path: &PathData, namespace: Namespace) -> ResolvedEntity {
        let (entity, errors) = self
            .walk
            .entity_of(self.module, self.resolution, path, namespace);

        (entity, errors.into_iter().map(type_error).collect())
    }

    /// The arguments a path is applied to, resolved as types.
    ///
    /// The language has no generics yet, so a path with arguments is reported; the arguments are
    /// resolved all the same, so that a mistake inside one is reported as the mistake it is.
    pub(crate) fn arguments_of(&mut self, path: &PathData) -> (Vec<Ty>, Vec<TypeError>) {
        let mut args = Vec::new();
        let mut errors = Vec::new();

        for arg in &path.root_args {
            let (ty, mut found) = self.type_of(arg);
            args.push(ty);
            errors.append(&mut found);
        }

        for segment in &path.segments {
            for arg in &segment.args {
                let (ty, mut found) = self.type_of(arg);
                args.push(ty);
                errors.append(&mut found);
            }
        }

        if !args.is_empty() {
            errors.push(TypeError::TypeArguments { name: path.name() });
        }

        (args, errors)
    }

    /// What a path written where a value belongs denotes.
    ///
    /// A bare name may denote an entity of a module, a constructor of a data type, or the
    /// primary constructor of a data type, which shares its name with the type. A name written
    /// after a data type is a constructor or a selector of a total label; a name written after
    /// any other entity is a name of a member, which the language does not have.
    pub(crate) fn value_member(&mut self, path: &PathData) -> ResolvedValue {
        let (_, mut errors) = self.arguments_of(path);
        let has_members = !path.segments.is_empty();
        let namespace = if has_members {
            Namespace::Ty
        } else {
            Namespace::Value
        };
        let (root, members, mut found) = self.root_of(path, namespace);
        errors.append(&mut found);

        let Some(root) = root else {
            // A bare name nothing declares may still be a constructor of a data type of the
            // module; a constructor is not a module-level name of its own.
            if !has_members
                && let Some(name) = path.root.name()
                && let Some(constructor) = self.own_constructor(name)
            {
                return (Some(ValueMember::Constructor(constructor)), errors);
            }

            return (None, errors);
        };

        let Ok(data) = AdtLoc::try_from(root.item.clone()) else {
            if let Some(name) = members.first() {
                errors.push(TypeError::NestedName { name: name.clone() });
            } else {
                return (Some(ValueMember::Entity(root)), errors);
            }

            return (None, errors);
        };
        let data = EntityLoc {
            module: root.module,
            item: data,
        };
        let (member, mut found) = self.data_value(&data, path, &members);
        errors.append(&mut found);

        (member, errors)
    }

    /// What a path written where a pattern belongs denotes.
    ///
    /// A bare cased name, or a name written after a data type, is a constructor; the name of a
    /// data type whose single constructor is private is the type pattern.
    pub(crate) fn pattern_member(&mut self, path: &PathData) -> ResolvedPattern {
        let (_, mut errors) = self.arguments_of(path);
        let has_members = !path.segments.is_empty();
        let (root, members, mut found) = self.root_of(path, Namespace::Ty);
        errors.append(&mut found);

        let Some(root) = root else {
            if !has_members
                && let Some(name) = path.root.name()
                && let Some(constructor) = self.own_constructor(name)
            {
                return (Some(PatternMember::Constructor(constructor)), errors);
            }

            return (None, errors);
        };

        let Ok(data) = AdtLoc::try_from(root.item.clone()) else {
            if let Some(name) = members.first() {
                errors.push(TypeError::NestedName { name: name.clone() });
            } else {
                errors.push(TypeError::NotAValue { name: path.name() });
            }

            return (None, errors);
        };
        let data = EntityLoc {
            module: root.module,
            item: data,
        };
        let (member, mut found) = self.data_pattern(&data, path, &members);
        errors.append(&mut found);

        (member, errors)
    }

    /// The entity a path is rooted at, and the names written after it.
    ///
    /// A path with names after it is rooted at a type or a module: a constructor and a selector
    /// are named inside a data type, and a data type is what a path before them denotes. A path
    /// of one name is rooted at the name in `namespace`.
    fn root_of(
        &mut self,
        path: &PathData,
        namespace: Namespace,
    ) -> (Option<EntityLoc>, Vec<Name>, Vec<TypeError>) {
        let members: Vec<Name> = path
            .segments
            .iter()
            .map(|segment| segment.name.clone())
            .collect();

        match path.anchor.clone() {
            PathAnchor::Item(entity) => (Some(entity), members, Vec::new()),
            // A binding, a function declared inside a body, and a type variable are the body's
            // own; the check answers for them before a path reaches here.
            PathAnchor::Binding(_) | PathAnchor::Local(_) | PathAnchor::TypeVar(_) => {
                (None, Vec::new(), Vec::new())
            },
            // The root is a name of the module `namespace` asks about; a name the module
            // declares in another namespace is not what the path is rooted at.
            PathAnchor::Unresolved => {
                let Some(name) = path.root.name() else {
                    return (None, members, Vec::new());
                };
                let Some(entry) = self.tree.scope().get(name) else {
                    return (None, members, Vec::new());
                };

                let entity = entry
                    .get(namespace)
                    .and_then(local_entity)
                    .or_else(|| entry.iter().find_map(|(_, target)| local_entity(target)));

                (entity, members, Vec::new())
            },
            // The root is what the import table resolved the name to; the names after it are
            // read inside what it denotes.
            PathAnchor::Use(import) => {
                let Some(target) = self.resolution.imports().get(&import).cloned() else {
                    return (None, members, Vec::new());
                };

                if let Some(entity) = target_entity(&target, namespace) {
                    return (Some(entity), members, Vec::new());
                }

                if members.is_empty() {
                    return (None, members, Vec::new());
                }

                self.walk_under(&target, &members)
            },
            // The names after the root are read among the modules of the project.
            PathAnchor::Project(project) => {
                let Some(project) = project.or_else(|| self.walk.project_of(self.module)) else {
                    return (None, members, vec![TypeError::Unresolved {
                        error: ResolveError::NoProject,
                    }]);
                };

                self.walk_in_prefixes(&project, &members)
            },
        }
    }

    /// The entity the names after an imported module reach, and the names written after it.
    fn walk_under(
        &mut self,
        target: &Target,
        names: &[Name],
    ) -> (Option<EntityLoc>, Vec<Name>, Vec<TypeError>) {
        let (Some((project, base)), Some(locator)) = (target.place(), target.module()) else {
            return (None, Vec::new(), Vec::new());
        };
        let project = project.clone();
        let base = base.clone();
        let locator = locator.clone();
        let mut last = None;

        for len in (1..=names.len()).rev() {
            let mut seen = Vec::new();

            match self
                .walk
                .walk_after(&project, &base, &locator, &names[..len], &mut seen)
            {
                Ok(found) => {
                    if let Some(entity) = found.ty().or_else(|| found.value()).cloned() {
                        return (Some(entity), names[len..].to_vec(), Vec::new());
                    }

                    // A module reached by the whole path is not a value.
                    if len == names.len() {
                        let name = names.last().cloned().unwrap_or_else(Name::missing);

                        return (None, Vec::new(), vec![TypeError::NotAValue { name }]);
                    }
                },
                Err(error) => last = Some(error),
            }
        }

        let errors = last
            .map(|error| TypeError::Unresolved { error })
            .into_iter()
            .collect();

        (None, Vec::new(), errors)
    }

    /// The entity the names of a project root reach, and the names written after it.
    fn walk_in_prefixes(
        &mut self,
        project: &ProjectId,
        names: &[Name],
    ) -> (Option<EntityLoc>, Vec<Name>, Vec<TypeError>) {
        let mut last = None;

        for len in (1..=names.len()).rev() {
            let mut seen = Vec::new();

            match self.walk.walk_in(project, &names[..len], &mut seen) {
                Ok(found) => {
                    if let Some(entity) = found.ty().or_else(|| found.value()).cloned() {
                        return (Some(entity), names[len..].to_vec(), Vec::new());
                    }

                    if len == names.len() {
                        let name = names.last().cloned().unwrap_or_else(Name::missing);

                        return (None, Vec::new(), vec![TypeError::NotAValue { name }]);
                    }
                },
                Err(error) => last = Some(error),
            }
        }

        let errors = last
            .map(|error| TypeError::Unresolved { error })
            .into_iter()
            .collect();

        (None, Vec::new(), errors)
    }

    /// What a name written inside a data type denotes where a value belongs.
    fn data_value(
        &mut self,
        data: &EntityLoc<AdtLoc>,
        path: &PathData,
        members: &[Name],
    ) -> ResolvedValue {
        let Some(shape) = self.data_shape(data) else {
            return (None, Vec::new());
        };

        if members.is_empty() {
            let name = path.name();
            let Some(index) = shape.constructor_named(&name) else {
                return (None, vec![TypeError::NotAValue { name }]);
            };

            if !self.constructor_visible(data, shape, index, true) {
                return (None, vec![TypeError::NotAValue { name }]);
            }

            return (
                Some(ValueMember::Constructor(ConstructorLoc::new(
                    data.clone(),
                    name,
                ))),
                Vec::new(),
            );
        }

        if members.len() > 1 {
            return (None, vec![TypeError::NestedName {
                name: members[1].clone(),
            }]);
        }

        let name = members[0].clone();

        if let Some(index) = shape.constructor_named(&name) {
            if self.constructor_visible(data, shape, index, false) {
                return (
                    Some(ValueMember::Constructor(ConstructorLoc::new(
                        data.clone(),
                        name,
                    ))),
                    Vec::new(),
                );
            }

            return (None, vec![TypeError::NotAValue { name }]);
        }

        if shape.total_label(&name).is_some() && self.label_visible(data, &name) {
            return (
                Some(ValueMember::Selector(SelectorLoc {
                    data: data.clone(),
                    label: name,
                })),
                Vec::new(),
            );
        }

        (None, vec![TypeError::NotAValue { name }])
    }

    /// What a name written inside a data type denotes where a pattern belongs.
    fn data_pattern(
        &mut self,
        data: &EntityLoc<AdtLoc>,
        path: &PathData,
        members: &[Name],
    ) -> ResolvedPattern {
        let Some(shape) = self.data_shape(data) else {
            return (None, Vec::new());
        };

        if members.is_empty() {
            let name = path.name();

            if name == data.item.name().cloned().unwrap_or_else(Name::missing)
                && shape.has_type_pattern()
            {
                return (
                    Some(PatternMember::TypePattern(TypePatternLoc {
                        data: data.clone(),
                    })),
                    Vec::new(),
                );
            }

            let Some(index) = shape.constructor_named(&name) else {
                return (None, vec![TypeError::NotAValue { name }]);
            };

            if !self.constructor_visible(data, shape, index, true) {
                return (None, vec![TypeError::NotAValue { name }]);
            }

            return (
                Some(PatternMember::Constructor(ConstructorLoc::new(
                    data.clone(),
                    name,
                ))),
                Vec::new(),
            );
        }

        if members.len() > 1 {
            return (None, vec![TypeError::NestedName {
                name: members[1].clone(),
            }]);
        }

        let name = members[0].clone();

        if let Some(index) = shape.constructor_named(&name)
            && self.constructor_visible(data, shape, index, false)
        {
            return (
                Some(PatternMember::Constructor(ConstructorLoc::new(
                    data.clone(),
                    name,
                ))),
                Vec::new(),
            );
        }

        (None, vec![TypeError::NotAValue { name }])
    }

    /// The resolved shape of a data type, if the check was given its module's surface.
    fn data_shape(&self, data: &EntityLoc<AdtLoc>) -> Option<&DataTypes> {
        self.deps.types(data.module)?.data(data)
    }

    /// Whether a constructor of a data type is visible where the path is written.
    ///
    /// Inside the module of the data type every constructor is visible. Outside it, only the
    /// public constructors are, and a bare name names the primary constructor alone
    /// ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn constructor_visible(
        &self,
        data: &EntityLoc<AdtLoc>,
        shape: &DataTypes,
        index: usize,
        bare: bool,
    ) -> bool {
        let constructor = &shape.constructors()[index];

        // Inside the module every constructor is visible, and a bare name may name any of them.
        if data.module == self.module {
            return true;
        }

        if !constructor.visibility.is_public() {
            return false;
        }

        let Some(interface) = self.interface_of(data) else {
            return false;
        };
        let Some(shows) = interface.data(data) else {
            return false;
        };

        if bare {
            constructor.primary && shows.constructors().contains(&constructor.name)
        } else {
            shows.constructors().contains(&constructor.name)
        }
    }

    /// Whether a total label of a data type is visible where the path is written.
    fn label_visible(&self, data: &EntityLoc<AdtLoc>, label: &Name) -> bool {
        if data.module == self.module {
            return true;
        }

        let Some(interface) = self.interface_of(data) else {
            return false;
        };

        interface
            .data(data)
            .is_some_and(|shows| shows.total_labels().contains(label))
    }

    /// The interface of the module the data type belongs to, if the closure holds one.
    fn interface_of(&self, data: &EntityLoc<AdtLoc>) -> Option<&Interface> {
        self.deps
            .closure()
            .interfaces()
            .get(&data.module)
            .map(|interface| &**interface)
    }

    /// A constructor of the module declared under a bare name, and not after a data type.
    fn own_constructor(&self, name: &Name) -> Option<ConstructorLoc> {
        let types = self.deps.types(self.module)?;

        types.datas().find_map(|(data, shape)| {
            shape
                .constructor_named(name)
                .map(|_| ConstructorLoc::new(data.clone(), name.clone()))
        })
    }

    /// The type a written path denotes.
    fn type_of_path(&mut self, path: &PathData) -> ResolvedType {
        let (args, mut errors) = self.arguments_of(path);

        // A type variable of the entity is a type, and it is not a name any module holds.
        if let PathAnchor::TypeVar(var) = &path.anchor {
            return (Ty::Param(var.clone()), errors);
        }

        let (entity, mut found) = self.entity_of(path, Namespace::Ty);
        errors.append(&mut found);

        let Some(entity) = entity else {
            return (Ty::Error, errors);
        };

        match AdtLoc::try_from(entity.item.clone()) {
            Ok(adt) => {
                let adt = EntityLoc {
                    module: entity.module,
                    item: adt,
                };

                (Ty::Adt { adt, args }, errors)
            },
            Err(_) => {
                errors.push(TypeError::NotAType { name: path.name() });
                (Ty::Error, errors)
            },
        }
    }
}

/// The entity a local target declares, where the target is an entity.
fn local_entity(target: &LocalTarget) -> Option<EntityLoc> {
    match target {
        LocalTarget::Item(entity) => Some(entity.clone()),
        LocalTarget::Use(_) => None,
    }
}

/// The entity a target denotes in a namespace.
fn target_entity(target: &Target, namespace: Namespace) -> Option<EntityLoc> {
    match namespace {
        Namespace::Ty => target.ty().cloned(),
        Namespace::Value => target.value().cloned(),
        Namespace::Module => None,
    }
}

/// The check's error for what the resolver found wrong with a path.
///
/// What a path denotes is the resolver's to find; how a body is told about it is the check's.
/// The three facts a stage that reads a body has words of its own for are the check's errors,
/// and everything else is the walk's report, read as it is.
fn type_error(error: ResolveError) -> TypeError {
    match error {
        ResolveError::NotAType { name } => TypeError::NotAType { name },
        ResolveError::NotAValue { name } => TypeError::NotAValue { name },
        ResolveError::NestedName { name } => TypeError::NestedName { name },
        error => TypeError::Unresolved { error },
    }
}
