//! A reference to a type, and a type variable.

use crate::{
    def_map::LocalScope,
    id::{EntityLoc, LocalDefId},
    item_data::TypeParameterData,
    name::Name,
    path::PathData,
};

/// A binder of a type-level lambda, by its de Bruijn index.
///
/// The index counts the lambdas enclosing the occurrence: `0` is the innermost binder. Alpha
/// equivalence is therefore structural, and no binder is owned by an external entity
/// ([ADR-0034]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BoundVar(pub u32);

/// A type as it is written.
///
/// The value owns what it names: a local target of a path is an [`EntityLoc`] of the
/// module that wrote the type, and a target in another module is the path itself,
/// unresolved. A type reference is therefore comparable, hashable, retainable, and
/// serializable on its own, without the item tree it came from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeRef {
    /// A path to a type.
    Path(PathData),
    /// The `_` of a type that is inferred.
    Infer,
    /// A function type: the parameters written on the left of the arrow, and the result.
    ///
    /// The parameters are as many as the function takes, so `(a, b) -> c` is one `Fn` of two
    /// parameters while `a -> b -> c` is a `Fn` of one whose result is another `Fn`. This is the
    /// canonical form of a fully applied function type ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Fn {
        /// The parameters, in the order the function takes them.
        params: Vec<TypeRef>,
        /// The result.
        ret: Box<TypeRef>,
    },
    /// A type-level function: its binders, and the type they abstract.
    ///
    /// The binders are referred to in the body by name, and the names are resolved against the
    /// enclosing lambdas and then the parameters of the entity ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Lam {
        /// The binders, in the order they are written.
        parameters: Vec<TypeParameterData>,
        /// The type the binders abstract.
        body: Box<TypeRef>,
    },
    /// A type a parameter hides behind `impl`: the class application after the keyword.
    ///
    /// It stands at the top of the parameter's type only. The lowering reads it into the
    /// hidden type parameter and the constraint binder of the function ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    Impl {
        /// The type written after `impl`, which is the class application.
        ty: Box<TypeRef>,
    },
    /// A type that is missing: the syntax was broken.
    Missing,
}

impl TypeRef {
    /// Resolves the anchors the paths of this type left unresolved.
    ///
    /// A type is read where a type belongs, so the names of it are looked for in the type
    /// namespace of the module that wrote them. A name a type lambda binds is not a name of the
    /// module: it is the binder, by its de Bruijn index.
    pub(crate) fn resolve(&mut self, scope: &LocalScope) {
        let mut bound = Vec::new();

        self.resolve_with_bound(scope, &[], &mut bound);
    }

    /// Resolves the type, with the parameters of the entity it is written in as type variables.
    ///
    /// A path rooted at a single name that is a binder of an enclosing type lambda is the
    /// binder, by its de Bruijn index; one that is a parameter of the data type is the type
    /// variable of that parameter; and the arguments written at either are resolved with the
    /// same parameters and binders, because both may be applied ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn resolve_with(&mut self, scope: &LocalScope, vars: &[(Name, TypeVarId)]) {
        let mut bound = Vec::new();

        self.resolve_with_bound(scope, vars, &mut bound);
    }

    /// Anchors the names of the type that name an entity the enclosing body declares.
    ///
    /// A type is read where it is written, and a type written inside a body may name a data
    /// type the `local` block declares. Such a name is a name the body knows, and it shadows
    /// the module's: a name the module resolution anchored to an item or an import is anchored
    /// here to the declaration of the block when one has the name ([ADR-0035]).
    ///
    /// A name a parameter of the entity or a binder of an enclosing type lambda names is left
    /// as it is: those are resolved before this and shadow the block.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub(crate) fn anchor_locals(&mut self, locals: &[(Name, crate::path::PathAnchor)]) {
        match self {
            Self::Path(path) => {
                if path.segments.is_empty()
                    && matches!(
                        path.anchor,
                        crate::path::PathAnchor::Unresolved
                            | crate::path::PathAnchor::Item(_)
                            | crate::path::PathAnchor::Use(_)
                    )
                    && let crate::path::PathRoot::Named(name) = &path.root
                    && let Some((_, anchor)) = locals.iter().rev().find(|(declared, anchor)| {
                        declared == name && matches!(anchor, crate::path::PathAnchor::Local(_))
                    })
                {
                    path.anchor = anchor.clone();
                }

                for arg in &mut path.root_args {
                    arg.anchor_locals(locals);
                }

                for segment in &mut path.segments {
                    for arg in &mut segment.args {
                        arg.anchor_locals(locals);
                    }
                }
            },
            Self::Fn { params, ret } => {
                for param in params {
                    param.anchor_locals(locals);
                }

                ret.anchor_locals(locals);
            },
            Self::Lam { body, .. } => body.anchor_locals(locals),
            Self::Impl { ty } => ty.anchor_locals(locals),
            Self::Infer | Self::Missing => {},
        }
    }

    /// Resolves a type with both the entity's parameters and the lambdas that enclose it.
    ///
    /// `bound` is the stack of binder names, outermost first: the index of a binder is its
    /// distance from the end of the stack.
    fn resolve_with_bound(
        &mut self,
        scope: &LocalScope,
        vars: &[(Name, TypeVarId)],
        bound: &mut Vec<Name>,
    ) {
        match self {
            Self::Path(path) => {
                if path.segments.is_empty()
                    && let crate::path::PathRoot::Named(name) = &path.root
                {
                    if let Some(index) = bound.iter().rev().position(|binder| binder == name) {
                        path.anchor = crate::path::PathAnchor::Bound(BoundVar(index as u32));

                        for arg in &mut path.root_args {
                            arg.resolve_with_bound(scope, vars, bound);
                        }

                        return;
                    }

                    if let Some((_, var)) = vars.iter().find(|(param, _)| param == name) {
                        path.anchor = crate::path::PathAnchor::TypeVar(var.clone());

                        for arg in &mut path.root_args {
                            arg.resolve_with_bound(scope, vars, bound);
                        }

                        return;
                    }
                }

                if vars.is_empty() && bound.is_empty() {
                    path.resolve_type(scope);

                    return;
                }

                if matches!(path.anchor, crate::path::PathAnchor::Unresolved)
                    && let Some(name) = path.root.name()
                {
                    path.anchor = scope.anchor_type(name);
                }

                for arg in &mut path.root_args {
                    arg.resolve_with_bound(scope, vars, bound);
                }

                for segment in &mut path.segments {
                    for arg in &mut segment.args {
                        arg.resolve_with_bound(scope, vars, bound);
                    }
                }
            },
            Self::Fn { params, ret } => {
                for param in params {
                    param.resolve_with_bound(scope, vars, bound);
                }
                ret.resolve_with_bound(scope, vars, bound);
            },
            Self::Lam { parameters, body } => {
                for parameter in parameters.iter() {
                    bound.push(parameter.name.clone());
                }

                body.resolve_with_bound(scope, vars, bound);

                bound.truncate(bound.len() - parameters.len());
            },
            Self::Impl { ty } => ty.resolve_with_bound(scope, vars, bound),
            Self::Infer | Self::Missing => {},
        }
    }
}

/// A type variable of an entity, named by its owner and its index in the declaration.
///
/// The name is stable, and the owner is what a dependent records. The owner is a module-level
/// entity today, and the enum leaves room for a class or impl member and for a local entity of
/// a body without changing the identity of the variables a type already holds ([ADR-0034],
/// [ADR-0038]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeVarId {
    /// What declares the variable.
    pub owner: TypeVarOwner,
    /// Which variable of that owner this is, counted from the start of its declaration.
    pub index: u32,
}

/// What declares a type variable.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeVarOwner {
    /// A module-level entity: a function, a data type, an alias, a class, or an impl.
    Entity(EntityLoc),
    /// A class or impl member: a method or an associated type.
    Member(crate::id::MemberLoc),
    /// A local entity of a body: a function, a constant, a data type, or an impl.
    Local(LocalDefId),
    /// A member of an impl declared inside a body ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    LocalMember(crate::id::LocalMemberId),
}
