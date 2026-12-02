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
    AdtLoc, AdtRef, AliasLoc, AssocLoc, ClassLoc, ConstructorLoc, EntityLoc, Interface,
    ItemLocLike, ItemTree, Kind, LocalAdtId, LocalDefId, LocalTarget, ModuleId, Name, Namespace,
    PathAnchor, PathData, PatternMember, ProjectId, Resolution, ResolveError, SelectorLoc, Target,
    TypePatternLoc, TypeRef, TypeVarId, TypeVarOwner, ValueMember, Walk,
};
use mlkc_hir_ty::{AliasType, CheckDeps, ClassApplication, DataTypes, Ty};
use rustc_hash::FxHashMap;

use crate::diagnostic::TypeError;

/// The type a written type denotes, and what could not be resolved.
pub(crate) type ResolvedType = (Ty, Vec<TypeError>);

/// The entity a path denotes, and what could not be resolved.
pub(crate) type ResolvedEntity = (Option<EntityLoc>, Vec<TypeError>);

/// What a path written where a value belongs denotes, and what could not be resolved.
pub(crate) type ResolvedValue = (Option<ValueMember>, Vec<TypeError>);

/// What a path written where a pattern belongs denotes, and what could not be resolved.
pub(crate) type ResolvedPattern = (Option<PatternMember>, Vec<TypeError>);

/// What expanding the aliases of a module produced: the shape of each, and what could not be.
pub(crate) type ResolvedAliases = (
    Vec<(EntityLoc<AliasLoc>, AliasType)>,
    Vec<(EntityLoc<AliasLoc>, TypeError)>,
);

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
    /// The aliases of the module that were expanded, by the entity of each.
    aliases: FxHashMap<EntityLoc<AliasLoc>, AliasType>,
    /// The aliases of the module being expanded, for a cycle to be a mistake and not a loop.
    visiting: Vec<EntityLoc<AliasLoc>>,
    /// The aliases a cycle was already reported at: a cycle is reported once at every alias of
    /// it, however many of them the expansion comes back through.
    reported_cycles: Vec<EntityLoc<AliasLoc>>,
    /// What expanding an alias found wrong, at the alias it is written in.
    alias_diagnostics: Vec<(EntityLoc<AliasLoc>, TypeError)>,
    /// Whether a `?` may stand in the type being resolved ([ADR-0034] §3.6).
    ///
    /// Only a type a body writes leaves a slot to inference: a signature is interface content,
    /// and an interface is a function of the text, never of a body.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    infer_allowed: bool,
    /// The data types the body being checked declares, by their ids ([ADR-0035]).
    ///
    /// A local data type is not an entity of a module, so the module's surface does not hold
    /// its shape: the check builds it where the `local` block is met and the resolver reads it
    /// here. The ids are unique in the body, so a nested block adds to the map and no block
    /// takes anything away.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    local_datas: FxHashMap<LocalAdtId, DataTypes>,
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
            aliases: FxHashMap::default(),
            visiting: Vec::new(),
            reported_cycles: Vec::new(),
            alias_diagnostics: Vec::new(),
            infer_allowed: false,
            local_datas: FxHashMap::default(),
        }
    }

    /// Records the shape of a data type the body declares ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub(crate) fn declare_local_data(&mut self, id: LocalAdtId, shape: DataTypes) {
        self.local_datas.insert(id, shape);
    }

    /// The shape of a data type the body declares.
    pub(crate) fn local_data(&self, id: LocalAdtId) -> Option<&DataTypes> {
        self.local_datas.get(&id)
    }

    /// The shapes of the data types the body declares, for the check to keep.
    pub(crate) fn local_datas(&self) -> &FxHashMap<LocalAdtId, DataTypes> {
        &self.local_datas
    }

    /// The type a written type denotes.
    ///
    /// The type must be of kind `Type` and every application in it is checked: a type written
    /// by a signature or by a body is a value type ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn type_of(&mut self, ty: &TypeRef) -> ResolvedType {
        self.type_of_in(ty, &[])
    }

    /// The type a written type denotes, where a body writes it ([ADR-0034] §3.6).
    ///
    /// A body may leave a type to inference, and a signature may not: the `?` of a body is
    /// the only hole the check solves for.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn type_of_body(&mut self, ty: &TypeRef) -> ResolvedType {
        self.infer_allowed = true;
        let resolved = self.type_of(ty);
        self.infer_allowed = false;

        resolved
    }

    /// A type a body writes as a type argument of a call, with its kind ([ADR-0034] §3.6).
    ///
    /// The type stands where the callee declares a parameter of some kind, not necessarily
    /// `Type`, so it is resolved without an expectation and its kind is read here; the caller
    /// compares it with the kind of the position ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn argument_of_body(
        &mut self,
        ty: &TypeRef,
        outer: &[Kind],
        member: &[Kind],
    ) -> (Ty, Kind, Vec<TypeError>) {
        self.infer_allowed = true;
        let (resolved, mut errors) = self.syntax_of(ty);
        self.infer_allowed = false;

        let resolved = self.reduce(resolved);
        let (kind, mut found) = self.kind_of(&resolved, outer, member);
        errors.append(&mut found);

        (resolved, kind, errors)
    }

    /// The type a written type denotes, with the kinds of the parameters it may name.
    ///
    /// `kinds` is the kind of every parameter of the entity the type is written in, in the order
    /// the parameters are declared. A data type resolves its fields with its own parameters; a
    /// body, whose type has no parameters, passes none ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn type_of_in(&mut self, ty: &TypeRef, kinds: &[Kind]) -> ResolvedType {
        self.type_of_member(ty, kinds, &[])
    }

    /// The type a written type denotes, with the class parameter kinds and the member's own.
    ///
    /// A member of a class or of an impl sees the parameters of its owner and its own: the
    /// variables of the two are told apart by their [`TypeVarOwner`] ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn type_of_member(
        &mut self,
        ty: &TypeRef,
        outer: &[Kind],
        member: &[Kind],
    ) -> ResolvedType {
        let (resolved, mut errors) = self.syntax_of(ty);

        self.expect_kind(
            &resolved,
            &Kind::Type,
            outer,
            member,
            &mut Vec::new(),
            &mut errors,
        );

        // A type a body writes is a type of the project: a projection reduces through the
        // canonical value the check was given, so that it is the type its normal form is
        // ([ADR-0038]). A surface is resolved before that value exists, and stays neutral.
        //
        // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
        (self.reduce(resolved), errors)
    }

    /// The normal form of a type the check resolves, through the canonical value it was given.
    ///
    /// A surface is resolved before the canonical value exists, and a type of it stays neutral.
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn reduce(&self, ty: Ty) -> Ty {
        match self.deps.canonical() {
            Some(canonical) => canonical.normalize(&ty),
            None => ty,
        }
    }

    /// The type a written type denotes, before its kinds are checked.
    fn syntax_of(&mut self, ty: &TypeRef) -> ResolvedType {
        match ty {
            // A mistake is the parser's and the lowering's to report; the type of it is the
            // error type, which absorbs whatever it meets. `?` is a type to infer, and only a
            // body may write one ([ADR-0034] §3.6).
            //
            // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
            TypeRef::Missing => (Ty::Error, Vec::new()),
            TypeRef::Infer => {
                if self.infer_allowed {
                    (Ty::Error, Vec::new())
                } else {
                    (Ty::Error, vec![TypeError::InferenceHere])
                }
            },
            // An `impl` stands at the top of a parameter's type, where the lowering has already
            // read it; one that reaches here is in a place the language does not have yet.
            TypeRef::Impl { .. } => (Ty::Error, vec![TypeError::ImplTypeHere]),
            TypeRef::Path(path) => self.type_of_path(path),
            TypeRef::Lam { parameters, body } => {
                let (mut ty, errors) = self.syntax_of(body);

                for parameter in parameters.iter().rev() {
                    ty = Ty::lam(parameter.kind.clone(), ty);
                }

                (ty, errors)
            },
            TypeRef::Fn { params, ret } => {
                let mut errors = Vec::new();
                let mut resolved = Vec::with_capacity(params.len());

                for param in params {
                    let (ty, mut found) = self.syntax_of(param);
                    resolved.push(ty);
                    errors.append(&mut found);
                }

                let (ret, mut found) = self.syntax_of(ret);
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

    /// The anchor a name of the module has in `namespace`, as the lowering left it.
    pub(crate) fn anchor(&self, name: &Name, namespace: Namespace) -> PathAnchor {
        self.tree.scope().anchor(name, namespace)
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
    /// The arguments are resolved all the same as a type, so that a mistake inside one is
    /// reported as the mistake it is. What an argument list means is the caller's to decide: a
    /// type applies its constructor to them, and a value or a pattern has no application yet.
    pub(crate) fn arguments_of(&mut self, path: &PathData) -> (Vec<Ty>, Vec<TypeError>) {
        let mut args = Vec::new();
        let mut errors = Vec::new();

        for arg in &path.root_args {
            let (ty, mut found) = self.syntax_of(arg);
            args.push(self.reduce(ty));
            errors.append(&mut found);
        }

        for segment in &path.segments {
            for arg in &segment.args {
                let (ty, mut found) = self.syntax_of(arg);
                args.push(self.reduce(ty));
                errors.append(&mut found);
            }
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
        // The type arguments of a value path are the instantiation list of the callee, which the
        // check reads: what the path denotes does not depend on them ([ADR-0034] §3.6).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        let mut errors = Vec::new();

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
        let (args, mut errors) = self.arguments_of(path);

        if !args.is_empty() {
            errors.push(TypeError::TypeArguments { name: path.name() });
        }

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
            PathAnchor::Binding(_)
            | PathAnchor::Local(_)
            | PathAnchor::TypeVar(_)
            | PathAnchor::Bound(_) => (None, Vec::new(), Vec::new()),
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

                // A bare name of a data type is the primary constructor that shares its name,
                // and the type is in the type namespace whichever namespace the use asks about
                // ([ADR-0035]).
                //
                // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
                if members.is_empty()
                    && let Some(entity) = target_entity(&target, Namespace::Ty)
                {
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
                    AdtRef::Module(data.clone()),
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
                        AdtRef::Module(data.clone()),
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
                    data: AdtRef::Module(data.clone()),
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
                    AdtRef::Module(data.clone()),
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
                    AdtRef::Module(data.clone()),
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
        // A path of two names whose first names a class is a projection: the second name is an
        // associated type of the class, and the path is the projection applied to its arguments
        // ([ADR-0036]).
        //
        // [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        if let Some(projection) = self.projection_of(path) {
            return projection;
        }

        let (args, mut errors) = self.arguments_of(path);

        // A type variable of the entity is a type, and it is not a name any module holds. An
        // applied one is the application of it, and its kind says whether the arguments fit. A
        // binder of a type lambda is the type it stands for ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        if let PathAnchor::Bound(var) = &path.anchor {
            let ty = if args.is_empty() {
                Ty::Bound(*var)
            } else {
                Ty::app(Ty::Bound(*var), args)
            };

            return (ty, errors);
        }

        if let PathAnchor::TypeVar(var) = &path.anchor {
            let ty = if args.is_empty() {
                Ty::Param(var.clone())
            } else {
                Ty::app(Ty::Param(var.clone()), args)
            };

            return (ty, errors);
        }

        // The name of a data type the body declares is not a name of the module: the shape the
        // check built where the `local` block was met is what the name denotes ([ADR-0035]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        if let PathAnchor::Local(LocalDefId::Data(id)) = path.anchor {
            let arity = self
                .local_data(id)
                .map_or(0, |shape| shape.parameters().len());

            if !path.segments.is_empty() {
                errors.push(TypeError::NestedName {
                    name: path.segments[0].name.clone(),
                });
            }

            if args.len() != arity {
                errors.push(TypeError::TypeArity {
                    ty: Ty::Adt {
                        adt: AdtRef::Local(id),
                        args: args.clone(),
                    },
                    expected: arity,
                    found: args.len(),
                });
            }

            return (
                Ty::Adt {
                    adt: AdtRef::Local(id),
                    args,
                },
                errors,
            );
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

                (
                    Ty::Adt {
                        adt: AdtRef::Module(adt),
                        args,
                    },
                    errors,
                )
            },
            Err(_) => {
                match AliasLoc::try_from(entity.item.clone()) {
                    Ok(alias) => {
                        let alias = EntityLoc {
                            module: entity.module,
                            item: alias,
                        };

                        (self.alias_of(&alias, args, &mut errors), errors)
                    },
                    Err(_) => {
                        errors.push(TypeError::NotAType { name: path.name() });
                        (Ty::Error, errors)
                    },
                }
            },
        }
    }

    /// The class application a written type denotes, when the type is written where a
    /// constraint, a superclass, or an impl head belongs.
    ///
    /// A class application is not a type: it names a dictionary, and its arguments are checked
    /// against the parameters of the class ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub(crate) fn class_application(
        &mut self,
        ty: &TypeRef,
        outer: &[Kind],
        member: &[Kind],
    ) -> (Option<ClassApplication>, Vec<TypeError>) {
        let TypeRef::Path(path) = ty else {
            return (None, vec![TypeError::NotAType {
                name: Name::missing(),
            }]);
        };

        if !path.segments.is_empty() {
            return (None, vec![TypeError::NestedName {
                name: path.segments[0].name.clone(),
            }]);
        }

        let (entity, mut errors) = self.entity_of(path, Namespace::Class);
        let Some(entity) = entity else {
            return (None, errors);
        };

        let Ok(class) = ClassLoc::try_from(entity.item.clone()) else {
            return (None, errors);
        };
        let class = EntityLoc {
            module: entity.module,
            item: class,
        };

        let Some(kinds) = self.class_kinds(&class) else {
            return (None, errors);
        };
        let (args, mut found) = self.arguments_of(path);
        errors.append(&mut found);

        if args.len() != kinds.len() {
            errors.push(TypeError::TypeArity {
                ty: Ty::Error,
                expected: kinds.len(),
                found: args.len(),
            });
        }

        for (arg, expected) in args.iter().zip(&kinds) {
            self.expect_kind(arg, expected, outer, member, &mut Vec::new(), &mut errors);
        }

        (Some(ClassApplication::new(class, args)), errors)
    }

    /// The class a path of a projection names, and the associated type it ends at.
    ///
    /// The answer is `None` when the path does not begin with a class: a path of a module or of
    /// a type is read by the walk of types, not here.
    fn projection_of(&mut self, path: &PathData) -> Option<ResolvedType> {
        let (last, prefix) = path.segments.split_last()?;

        let mut class_path = path.clone();
        class_path.segments = prefix.to_vec();

        let (entity, _) = self.entity_of(&class_path, Namespace::Class);
        let entity = entity?;
        let Ok(class) = ClassLoc::try_from(entity.item.clone()) else {
            return None;
        };
        let class = EntityLoc {
            module: entity.module,
            item: class,
        };

        let Some(assoc) = self.assoc_loc(&class, &last.name) else {
            return Some((Ty::Error, vec![TypeError::NotAType {
                name: last.name.clone(),
            }]));
        };

        let (args, errors) = self.arguments_of(path);

        Some((Ty::Project { class, assoc, args }, errors))
    }

    /// The associated type `name` of `class`, if the class declares one.
    pub(crate) fn assoc_loc(
        &self,
        class: &EntityLoc<ClassLoc>,
        name: &Name,
    ) -> Option<EntityLoc<AssocLoc>> {
        if class.module == self.module {
            let data = class.item.data_in(self.tree)?;
            let member = data
                .members
                .iter()
                .find(|member| &member.name == name && member.disambiguator == 0)?;

            let mlkc_hir_def::item_data::ClassMember::Assoc(_) = &member.data else {
                return None;
            };

            return Some(EntityLoc {
                module: class.module,
                item: AssocLoc {
                    class: class.clone(),
                    name: name.clone(),
                    disambiguator: 0,
                },
            });
        }

        let shape = self.deps.types(class.module)?.class(class)?;

        shape
            .associates()
            .iter()
            .find(|assoc| &assoc.assoc().item.name == name)
            .map(|assoc| assoc.assoc().clone())
    }

    /// The kind of a resolved type, and what checking it found wrong.
    ///
    /// `outer` is the kinds of the parameters of the entity the type is written in, and
    /// `member` the kinds of the own parameters of the member, if there is one ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub(crate) fn kind_of(
        &self,
        ty: &Ty,
        outer: &[Kind],
        member: &[Kind],
    ) -> (Kind, Vec<TypeError>) {
        let mut errors = Vec::new();
        let kind = self.kind_of_bound(ty, outer, member, &mut Vec::new(), &mut errors);

        (kind, errors)
    }

    /// The kinds of the parameters of a class, in the order it declares them.
    pub(crate) fn class_kinds(&self, class: &EntityLoc<ClassLoc>) -> Option<Vec<Kind>> {
        if class.module == self.module {
            return class.item.data_in(self.tree).map(|data| {
                data.parameters
                    .iter()
                    .map(|parameter| parameter.kind.clone())
                    .collect()
            });
        }

        self.deps
            .types(class.module)?
            .class(class)
            .map(|shape| shape.parameter_kinds().to_vec())
    }

    /// The kinds of a projection: the class's arguments, the associated type's own arguments,
    /// and the kind the projection has once they are supplied.
    fn projection_kinds(
        &self,
        class: &EntityLoc<ClassLoc>,
        assoc: &EntityLoc<AssocLoc>,
    ) -> Option<(Vec<Kind>, Vec<Kind>, Kind)> {
        let class_kinds = self.class_kinds(class)?;

        if class.module == self.module {
            let data = class.item.data_in(self.tree)?;
            let member = data.members.iter().find(|member| {
                member.name == assoc.item.name && member.disambiguator == assoc.item.disambiguator
            })?;

            let mlkc_hir_def::item_data::ClassMember::Assoc(data) = &member.data else {
                return None;
            };
            let own_kinds = data
                .parameters
                .iter()
                .map(|parameter| parameter.kind.clone())
                .collect();

            return Some((class_kinds, own_kinds, Kind::Type));
        }

        let shape = self.deps.types(class.module)?.class(class)?;
        let assoc = shape.assoc(assoc)?;

        Some((
            class_kinds,
            assoc.parameter_kinds().to_vec(),
            assoc.kind().clone(),
        ))
    }

    /// Expands every alias the module declares, and returns them in declaration order.
    ///
    /// An alias may name another alias of the module, declared before or after it, so the
    /// expansion is a depth-first walk over the declarations; a cycle is a mistake reported at
    /// every alias of it ([ADR-0041]).
    ///
    /// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    pub(crate) fn resolve_aliases(&mut self) -> ResolvedAliases {
        let aliases: Vec<EntityLoc<AliasLoc>> = self
            .tree
            .entities()
            .filter_map(|(item, _)| {
                AliasLoc::try_from(item.clone()).ok().map(|alias| {
                    EntityLoc {
                        module: self.module,
                        item: alias,
                    }
                })
            })
            .collect();

        for alias in &aliases {
            self.ensure_alias(alias);
        }

        let shapes = aliases
            .into_iter()
            .filter_map(|alias| {
                self.aliases
                    .get(&alias)
                    .cloned()
                    .map(|shape| (alias, shape))
            })
            .collect();

        (shapes, std::mem::take(&mut self.alias_diagnostics))
    }

    /// The shape of an alias, expanding it where it is of this module.
    fn alias_shape(&mut self, alias: &EntityLoc<AliasLoc>) -> Option<AliasType> {
        if alias.module == self.module {
            self.ensure_alias(alias);

            return self.aliases.get(alias).cloned();
        }

        self.deps.types(alias.module)?.alias(alias).cloned()
    }

    /// Expands one alias of the module, if it is not expanded already.
    fn ensure_alias(&mut self, alias: &EntityLoc<AliasLoc>) {
        if self.aliases.contains_key(alias) {
            return;
        }

        if let Some(position) = self.visiting.iter().position(|it| it == alias) {
            // Every alias of the cycle is reported where it is written, not only the one the
            // expansion came back to ([ADR-0041]).
            //
            // [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
            for member in self.visiting[position..].iter().cloned() {
                if self.reported_cycles.contains(&member) {
                    continue;
                }

                self.reported_cycles.push(member.clone());
                self.alias_diagnostics
                    .push((member.clone(), TypeError::AliasCycle { alias: member.item }));
            }

            return;
        }

        let Some(data) = alias.item.data_in(self.tree).cloned() else {
            return;
        };

        self.visiting.push(alias.clone());

        let owner = EntityLoc::from(alias.clone());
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

        let (body, errors) = match &data.ty {
            Some(ty) => self.syntax_of(ty),
            None => (Ty::Error, Vec::new()),
        };

        for error in errors {
            self.alias_diagnostics.push((alias.clone(), error));
        }

        // The kind of the alias is the kind of the constructor its parameters make of the body:
        // the parameter kinds fold over the kind of the body, and the body is checked with its
        // own parameters in scope ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        let constructor = AliasType::constructor_of(&parameters, &parameter_kinds, body.clone());
        let mut kind_errors = Vec::new();
        let kind = self.kind_of_bound(&constructor, &[], &[], &mut Vec::new(), &mut kind_errors);

        for error in kind_errors {
            self.alias_diagnostics.push((alias.clone(), error));
        }

        self.aliases.insert(
            alias.clone(),
            AliasType::new(parameters, parameter_kinds, body, kind),
        );

        self.visiting.pop();
    }

    /// The body of an alias applied to `args` ([ADR-0041]).
    ///
    /// A bare alias is its constructor: the body with the parameters of the alias as the type
    /// variables of the alias. An application substitutes the arguments, and a partial one is an
    /// arity error, the way an application of a data type is ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    fn alias_of(
        &mut self,
        alias: &EntityLoc<AliasLoc>,
        args: Vec<Ty>,
        errors: &mut Vec<TypeError>,
    ) -> Ty {
        let Some(shape) = self.alias_shape(alias) else {
            return Ty::Error;
        };

        // A bare alias is its constructor, and an application of it substitutes the arguments:
        // the constructor is a lambda over the parameters, so applying it β-reduces ([ADR-0034]).
        // An application supplies the declared arity, the way an application of a data type does.
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        if !args.is_empty() && args.len() != shape.parameters().len() {
            errors.push(TypeError::AliasArity {
                alias: alias.item.clone(),
                expected: shape.parameters().len(),
                found: args.len(),
            });

            return Ty::Error;
        }

        Ty::app(shape.constructor(), args)
    }

    /// The kind of a resolved type, checking every application in it.
    ///
    /// Kind checking is bottom-up: a constructor of an arrow kind takes an argument of the
    /// kinds its arrows name, and anything else is an error at the node that wrote it ([ADR-0034]).
    /// The error type is accepted at every kind and carries no error of its own.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn kind_of_bound(
        &self,
        ty: &Ty,
        outer: &[Kind],
        member: &[Kind],
        bound: &mut Vec<Kind>,
        errors: &mut Vec<TypeError>,
    ) -> Kind {
        match ty {
            Ty::Error => Kind::Type,
            // A dictionary is a value of kind `Type`, and its arguments are the class's.
            Ty::Dict { args, .. } => {
                for arg in args {
                    self.expect_kind(arg, &Kind::Type, outer, member, bound, errors);
                }

                Kind::Type
            },
            // A parameter of the entity being resolved is the variable the lowerer anchored it
            // to; its kind is the one the declaration wrote. A member of a class or an impl has
            // its own parameters beside the ones of its owner ([ADR-0038]).
            //
            // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
            Ty::Param(var) => {
                let kinds = match &var.owner {
                    TypeVarOwner::Member(_) | TypeVarOwner::LocalMember(_) => member,
                    TypeVarOwner::Entity(_) | TypeVarOwner::Local(_) => outer,
                };

                kinds.get(var.index as usize).cloned().unwrap_or(Kind::Type)
            },
            // A binder of an enclosing lambda is the kind the lambda declared for it.
            Ty::Bound(var) => {
                bound
                    .len()
                    .checked_sub(var.0 as usize + 1)
                    .and_then(|index| bound.get(index))
                    .cloned()
                    .unwrap_or(Kind::Type)
            },
            Ty::Arrow => Kind::arrow(Kind::Type, Kind::arrow(Kind::Type, Kind::Type)),
            Ty::Lam { kind, body, .. } => {
                bound.push(kind.clone());

                let body = self.kind_of_bound(body, outer, member, bound, errors);

                bound.pop();

                Kind::arrow(kind.clone(), body)
            },
            Ty::Fn { params: tys, ret } => {
                for ty in tys {
                    self.expect_kind(ty, &Kind::Type, outer, member, bound, errors);
                }

                self.expect_kind(ret, &Kind::Type, outer, member, bound, errors);

                Kind::Type
            },
            Ty::Adt { adt, args } => {
                let Some(kinds) = self.data_kinds(adt) else {
                    return Kind::Type;
                };

                let subject = Ty::Adt {
                    adt: adt.clone(),
                    args: Vec::new(),
                };

                self.constructor_kind(
                    &subject,
                    &kinds,
                    Kind::Type,
                    args,
                    outer,
                    member,
                    bound,
                    errors,
                )
            },
            // A projection is the associated type applied to the class's arguments and then its
            // own: the kinds are the class's and the associated type's, in that order, and a
            // shorter list of arguments is a partial application ([ADR-0034]).
            //
            // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
            Ty::Project { class, assoc, args } => {
                let Some((class_kinds, own_kinds, result)) = self.projection_kinds(class, assoc)
                else {
                    return Kind::Type;
                };

                let kinds: Vec<Kind> = class_kinds.into_iter().chain(own_kinds).collect();
                let subject = Ty::Project {
                    class: class.clone(),
                    assoc: assoc.clone(),
                    args: Vec::new(),
                };

                self.constructor_kind(&subject, &kinds, result, args, outer, member, bound, errors)
            },
            Ty::App { fun, args } => {
                // A `?` applied to arguments is a constructor inference leaves open: its kind is
                // the one the position expects, and its arguments are types ([ADR-0034] §3.6).
                //
                // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
                if fun.is_error() {
                    for arg in args {
                        self.expect_kind(arg, &Kind::Type, outer, member, bound, errors);
                    }

                    return Kind::Type;
                }

                let mut kind = self.kind_of_bound(fun, outer, member, bound, errors);

                if kind.as_arrow().is_none() {
                    errors.push(TypeError::NotATypeConstructor {
                        ty: (**fun).clone(),
                    });

                    return Kind::Type;
                }

                // A partial application is a value of the remaining arrow kind: `Reader[r]` is
                // the reader constructor, and `Reader[r][a]` is the function type ([ADR-0034]).
                //
                // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
                let arity = kind.arity();

                if args.len() > arity {
                    errors.push(TypeError::TypeArity {
                        ty: (**fun).clone(),
                        expected: arity,
                        found: args.len(),
                    });

                    return Kind::Type;
                }

                for arg in args {
                    let Kind::Arrow(from, to) = kind else {
                        break;
                    };

                    self.expect_kind(arg, &from, outer, member, bound, errors);
                    kind = *to;
                }

                kind
            },
        }
    }

    /// The kind of a constructor applied to `args`, checking the kinds of the arguments.
    ///
    /// A constructor of the kinds takes as many arguments as there are arrows, and a shorter
    /// list is a partial application of the remaining arrow kind ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    #[expect(
        clippy::too_many_arguments,
        reason = "the kind context and the error sink are the state of the walk"
    )]
    fn constructor_kind(
        &self,
        subject: &Ty,
        kinds: &[Kind],
        result: Kind,
        args: &[Ty],
        outer: &[Kind],
        member: &[Kind],
        bound: &mut Vec<Kind>,
        errors: &mut Vec<TypeError>,
    ) -> Kind {
        if args.is_empty() {
            return kinds
                .iter()
                .rev()
                .fold(result, |result, kind| Kind::arrow(kind.clone(), result));
        }

        // A partial application is the constructor of the remaining arguments: the arguments
        // written consume the kinds in order, and the rest stay arrows over the result
        // ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        if args.len() > kinds.len() {
            errors.push(TypeError::TypeArity {
                ty: subject.clone(),
                expected: kinds.len(),
                found: args.len(),
            });

            return result;
        }

        for (arg, expected) in args.iter().zip(kinds) {
            self.expect_kind(arg, expected, outer, member, bound, errors);
        }

        kinds[args.len()..]
            .iter()
            .rev()
            .fold(result, |result, kind| Kind::arrow(kind.clone(), result))
    }

    /// Checks that a type has a kind, reporting the kind it has where it does not.
    fn expect_kind(
        &self,
        ty: &Ty,
        expected: &Kind,
        outer: &[Kind],
        member: &[Kind],
        bound: &mut Vec<Kind>,
        errors: &mut Vec<TypeError>,
    ) {
        if ty.is_error() {
            return;
        }

        let found = self.kind_of_bound(ty, outer, member, bound, errors);

        if &found != expected {
            errors.push(TypeError::KindMismatch {
                expected: expected.clone(),
                found,
            });
        }
    }

    /// The kinds of the parameters of a data type, in the order it declares them.
    ///
    /// A data type of the module being resolved is read from its own declaration, which the
    /// surface of the module does not hold yet; one of another module is read from the surface
    /// the stage was given ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn data_kinds(&self, adt: &AdtRef) -> Option<Vec<Kind>> {
        let adt = match adt {
            AdtRef::Module(adt) => adt,
            // The kinds of a local data type come from the shape the check built for it: the
            // body is where its declaration is, and no module surface holds it ([ADR-0035]).
            //
            // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
            AdtRef::Local(id) => {
                return self
                    .local_data(*id)
                    .map(|shape| shape.parameter_kinds().to_vec());
            },
        };

        if adt.module == self.module {
            return adt.item.data_in(self.tree).map(|data| {
                data.parameters
                    .iter()
                    .map(|parameter| parameter.kind.clone())
                    .collect()
            });
        }

        self.interface_of(adt)?
            .data(adt)
            .map(|data| data.parameters().to_vec())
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
        Namespace::Class => target.class().cloned(),
        Namespace::Impl => target.implementation().cloned(),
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
