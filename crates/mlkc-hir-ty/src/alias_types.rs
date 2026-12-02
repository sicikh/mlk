//! The resolved shape of one type alias: its parameters and the type it stands for.
//!
//! An alias is transparent: a reader of a type that names it expands it to the body, and no
//! stage after resolution sees the alias ([ADR-0034], [ADR-0041]). The body keeps the
//! parameters of the alias as [`Ty::Param`]s of the alias entity, so a bare application denotes
//! the alias constructor and a full one substitutes the arguments.
//!
//! [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
//! [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md

use mlkc_hir_def::{BoundVar, Kind};

use crate::ty::Ty;

/// The resolved shape of one type alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasType {
    /// The parameters of the alias, as the parameters of the alias's own type variables.
    parameters: Vec<Ty>,
    /// The kinds of the parameters, in the order they are declared.
    parameter_kinds: Vec<Kind>,
    /// The body, with the parameters as [`Ty::Param`]s of the alias.
    body: Ty,
    /// The kind of the constructor: the parameter kinds folded over the kind of the body.
    kind: Kind,
}

impl AliasType {
    /// The resolved shape of an alias.
    pub fn new(parameters: Vec<Ty>, parameter_kinds: Vec<Kind>, body: Ty, kind: Kind) -> Self {
        Self {
            parameters,
            parameter_kinds,
            body,
            kind,
        }
    }

    /// The parameters of the alias, as parameters of its own type variables.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The kinds of the parameters, in the order they are declared.
    pub fn parameter_kinds(&self) -> &[Kind] {
        &self.parameter_kinds
    }

    /// The body, with the parameters as [`Ty::Param`]s of the alias.
    pub fn body(&self) -> &Ty {
        &self.body
    }

    /// The shape with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        Self {
            parameters: self.parameters.iter().map(&mut *f).collect(),
            parameter_kinds: self.parameter_kinds.clone(),
            body: f(&self.body),
            kind: self.kind.clone(),
        }
    }

    /// The kind of the alias as a constructor: the parameter kinds folded over the kind of the
    /// body. `Reader` has one parameter and the kind `Type -> Type -> Type`, because its body has
    /// kind `Type -> Type` ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    /// The alias as a type-level constructor: its parameters abstracted with [`Ty::lam`], in the
    /// order they are declared.
    ///
    /// The body holds the parameters as [`Ty::Param`]s of the alias; abstracting replaces each of
    /// them with a binder of the lambda being built. `Ty::lam` normalizes by η, so a constructor
    /// that is a partial application of a data type or of the arrow is that application, not
    /// a lambda around it ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub fn constructor(&self) -> Ty {
        Self::constructor_of(&self.parameters, &self.parameter_kinds, self.body.clone())
    }

    /// The constructor of an alias whose body is `body`, abstracting `parameters` with the kinds
    /// they are declared with.
    pub fn constructor_of(parameters: &[Ty], parameter_kinds: &[Kind], body: Ty) -> Ty {
        let mut ty = body;

        for (parameter, kind) in parameters.iter().zip(parameter_kinds).rev() {
            ty = ty.substitute(std::slice::from_ref(parameter), &[Ty::Bound(BoundVar(0))]);
            ty = Ty::lam(kind.clone(), ty);
        }

        ty
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, AdtLoc, Attributes, BoundVar, EntityData, EntityLoc, ItemSyntaxLoc,
        ItemTreeBuilder, Kind, ModuleId, Name, PathRoot, PlainPath, PlainPathId, TypeVarId,
        TypeVarOwner, Visibility,
    };
    use mlkc_vfs::FileId;

    use super::AliasType;
    use crate::Ty;

    fn adt(name: &str) -> EntityLoc<AdtLoc> {
        let mut builder = ItemTreeBuilder::new(
            ModuleId(FileId::from_raw(0)),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
        );
        builder.declare(
            Some(Name::new(name)),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );

        let tree = builder.finish();
        let (item, _) = tree
            .entities()
            .next()
            .expect("the data type to be declared");

        EntityLoc {
            module: tree.module(),
            item: AdtLoc::try_from(item).expect("a data type"),
        }
    }

    #[test]
    fn a_constructor_binds_its_parameters_and_applying_it_substitutes_them() {
        let data = adt("Pair");
        let owner = EntityLoc::from(data.clone());
        let parameter = Ty::Param(TypeVarId {
            owner: TypeVarOwner::Entity(owner),
            index: 0,
        });
        let body = Ty::Adt {
            adt: data.clone().into(),
            args: vec![parameter.clone(), parameter.clone()],
        };

        let constructor = AliasType::constructor_of(&[parameter], &[Kind::Type], body);

        assert_eq!(constructor, Ty::Lam {
            binder: BoundVar(0),
            kind: Kind::Type,
            body: Box::new(Ty::Adt {
                adt: data.clone().into(),
                args: vec![Ty::Bound(BoundVar(0)), Ty::Bound(BoundVar(0))],
            }),
        });

        let int = Ty::adt(adt("Int"));
        assert_eq!(Ty::app(constructor, vec![int.clone()]), Ty::Adt {
            adt: data.into(),
            args: vec![int.clone(), int],
        });
    }
}
