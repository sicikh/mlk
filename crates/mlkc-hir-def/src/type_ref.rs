//! A reference to a type, and a type variable.

use crate::{
    def_map::{LocalScope, Namespace},
    id::{EntityLoc, LocalDefId},
    path::PathData,
};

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
    /// A type that is missing: the syntax was broken.
    Missing,
}

impl TypeRef {
    /// Resolves the anchors the paths of this type left unresolved.
    ///
    /// A type is read where a type belongs, so the names of it are looked for in the type
    /// namespace of the module that wrote them.
    pub(crate) fn resolve(&mut self, scope: &LocalScope) {
        match self {
            Self::Path(path) => path.resolve(scope, Namespace::Ty),
            Self::Fn { params, ret } => {
                for param in params {
                    param.resolve(scope);
                }
                ret.resolve(scope);
            },
            Self::Infer | Self::Missing => {},
        }
    }

    /// Resolves the type, with the parameters of the entity it is written in as type variables.
    ///
    /// A path rooted at a single name that is a parameter of the data type is the type variable
    /// of that parameter, and the arguments written at it are resolved with the same parameters,
    /// because a parameter of an arrow kind may be applied ([ADR-0034]); every other type is
    /// read the way [`TypeRef::resolve`] reads it.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn resolve_with(
        &mut self,
        scope: &LocalScope,
        vars: &[(crate::name::Name, TypeVarId)],
    ) {
        match self {
            Self::Path(path) => {
                if path.segments.is_empty()
                    && let crate::path::PathRoot::Named(name) = &path.root
                    && let Some((_, var)) = vars.iter().find(|(param, _)| param == name)
                {
                    path.anchor = crate::path::PathAnchor::TypeVar(var.clone());

                    for arg in &mut path.root_args {
                        arg.resolve_with(scope, vars);
                    }

                    return;
                }

                path.resolve(scope, Namespace::Ty);
            },
            Self::Fn { params, ret } => {
                for param in params {
                    param.resolve_with(scope, vars);
                }
                ret.resolve_with(scope, vars);
            },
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
    /// A local entity of a body: a function, a constant, a data type, or an impl.
    Local(LocalDefId),
}
