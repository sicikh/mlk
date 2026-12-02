//! The type surface of a module: the types of its entities, as the modules that read it see them.

use mlkc_hir_def::{
    AdtLoc, AliasLoc, BodyEntityLoc, BodyLoc, ClassLoc, EntityLoc, ImplLoc, ItemLoc, ItemLocLike,
    Kind, MemberLoc, MemberOwner, Name,
};
use mlkc_stdx::FxIndexMap;

use crate::{
    alias_types::AliasType,
    class_types::{ClassType, ConstraintEquation},
    data_types::DataTypes,
    impl_types::ImplType,
    ty::Ty,
};

/// The types of a module's entities.
///
/// It is resolved from the signatures the module writes and from nothing else: no body is read
/// to build one ([ADR-0017]). A reader reads a type by the [`EntityLoc`] its resolution gave it,
/// and the value stands on its own --- no arena of the writer is retained to interpret it
/// ([ADR-0010]).
///
/// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
/// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleTypes {
    /// The type of every entity that has one, in the order the module declares them.
    types: FxIndexMap<EntityLoc, Ty>,
    /// The shape of every data type that has one, in the order the module declares them.
    datas: FxIndexMap<EntityLoc<AdtLoc>, DataTypes>,
    /// The shape of every type alias, in the order the module declares them.
    aliases: FxIndexMap<EntityLoc<AliasLoc>, AliasType>,
    /// The shape of every class, in the order the module declares them.
    classes: FxIndexMap<EntityLoc<ClassLoc>, ClassType>,
    /// The shape of every impl, in the order the module declares them.
    impls: FxIndexMap<EntityLoc<ImplLoc>, ImplType>,
    /// The type of every class or impl member, in the order the module declares them.
    members: FxIndexMap<MemberLoc, Ty>,
    /// The type every member crosses the ABI as when a dictionary holds it, in the same order.
    ///
    /// A member of a class is its declared method type; a member of an impl is the type the
    /// class declares as well, because one dictionary of a class holds functions of one shape
    /// whatever the impl is ([ADR-0040]). The map is what `member_abi_signature` reads, and it
    /// is resolved with the class's surface at hand.
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    member_abis: FxIndexMap<MemberLoc, Ty>,
    /// The constraints of every function that binds some, in the order it declares them.
    constraints: FxIndexMap<EntityLoc, Vec<crate::ClassApplication>>,
    /// The names of the binders of those constraints, in the same order.
    ///
    /// A named entry at a call names a binder of the callee, and the name is signature data:
    /// it is read wherever the callee is, across a module boundary included ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    constraint_names: FxIndexMap<EntityLoc, Vec<Name>>,
    /// The constraints of every class or impl member that binds some.
    member_constraints: FxIndexMap<MemberLoc, Vec<crate::ClassApplication>>,
    /// The names of the binders of those constraints, in the same order.
    member_constraint_names: FxIndexMap<MemberLoc, Vec<Name>>,
    /// The associated-type equations of every function that writes some ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    constraint_equations: FxIndexMap<EntityLoc, Vec<ConstraintEquation>>,
    /// The associated-type equations of every member that writes some.
    member_constraint_equations: FxIndexMap<MemberLoc, Vec<ConstraintEquation>>,
    /// The kinds of the type parameters of every entity that declares some, in the order they
    /// are declared ([ADR-0034]).
    ///
    /// A use that writes a type argument for a parameter kind-checks it, and the kinds are
    /// signature data, read wherever the callee is ([ADR-0037]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    entity_parameter_kinds: FxIndexMap<EntityLoc, Vec<Kind>>,
    /// The kinds of a class or impl member's own type parameters, in the order they are declared.
    member_parameter_kinds: FxIndexMap<MemberLoc, Vec<Kind>>,
}

impl ModuleTypes {
    /// A surface of no types.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records the type of an entity, replacing what it had.
    pub fn insert(&mut self, entity: EntityLoc, ty: Ty) -> Option<Ty> {
        self.types.insert(entity, ty)
    }

    /// The type of an entity, if the surface holds one.
    pub fn get(&self, entity: &EntityLoc) -> Option<&Ty> {
        self.types.get(entity)
    }

    /// Records the kinds of the type parameters of an entity, in declaration order ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub fn insert_parameter_kinds(&mut self, entity: EntityLoc, kinds: Vec<Kind>) {
        self.entity_parameter_kinds.insert(entity, kinds);
    }

    /// The kinds of the type parameters of an entity, in declaration order.
    pub fn parameter_kinds(&self, entity: &EntityLoc) -> Option<&[Kind]> {
        self.entity_parameter_kinds.get(entity).map(Vec::as_slice)
    }

    /// Records the kinds of a member's own type parameters, in declaration order.
    pub fn insert_member_parameter_kinds(&mut self, member: MemberLoc, kinds: Vec<Kind>) {
        self.member_parameter_kinds.insert(member, kinds);
    }

    /// The kinds of a member's own type parameters, in declaration order.
    pub fn member_parameter_kinds(&self, member: &MemberLoc) -> Option<&[Kind]> {
        self.member_parameter_kinds.get(member).map(Vec::as_slice)
    }

    /// The type of the body an owner declares: a function's signature, or a method's.
    pub fn signature_of(&self, owner: &BodyEntityLoc) -> Option<&Ty> {
        match &owner.item {
            BodyLoc::Function(loc) => {
                self.get(&EntityLoc {
                    module: owner.module,
                    item: ItemLoc::Function(loc.clone()),
                })
            },
            BodyLoc::Const(loc) => {
                self.get(&EntityLoc {
                    module: owner.module,
                    item: ItemLoc::Const(loc.clone()),
                })
            },
            BodyLoc::Member(member) => self.member(member),
        }
    }

    /// The signature of a body as the ABI carries it ([ADR-0037], [ADR-0040]).
    ///
    /// A declaration's constraints are dictionaries the caller supplies, and they cross as
    /// hidden parameters before the parameters the surface writes: the binders in the order
    /// they are declared, then the `impl` arguments in parameter order.
    /// A member takes the dictionary of its class first, because a dictionary field is a
    /// function applied to it ([ADR-0040]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub fn abi_signature_of(&self, owner: &BodyEntityLoc) -> Option<Ty> {
        match &owner.item {
            BodyLoc::Function(loc) => {
                self.abi_signature(&EntityLoc {
                    module: owner.module,
                    item: ItemLoc::Function(loc.clone()),
                })
            },
            BodyLoc::Const(_) => self.signature_of(owner).cloned(),
            BodyLoc::Member(member) => self.member_abi_signature(member),
        }
    }

    /// The ABI signature of a function entity: the dictionaries of its constraints first.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    pub fn abi_signature(&self, entity: &EntityLoc) -> Option<Ty> {
        let ty = self.get(entity)?;
        let Ty::Fn { params, ret } = ty else {
            return Some(ty.clone());
        };
        let dictionaries: Vec<Ty> = self
            .constraints(entity)
            .unwrap_or_default()
            .iter()
            .map(dictionary_type)
            .collect();

        Some(with_dictionaries(dictionaries, params, ret))
    }

    /// The ABI signature of a class or impl member: the dictionary of the class, the
    /// dictionaries of the member's own constraints, then the parameters the class declares.
    ///
    /// The parameters and the result are the class's declared method type, not the impl's
    /// instantiation of it: every dictionary of a class holds functions of one shape, so that
    /// a call through a dictionary has one shape whatever the impl is ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    fn member_abi_signature(&self, member: &MemberLoc) -> Option<Ty> {
        // The class of the member is the class of the impl's head, which may live in another
        // module than the impl: an impl of a class of the standard library is one. What the
        // signature needs of the class is the dictionary it is called with, and the head says
        // that; the method type the class declares is what the surface recorded next to the
        // member ([`ModuleTypes::insert_member_abi`]).
        let (class, receiver_args) = match &member.owner {
            MemberOwner::Class(class) => (class.clone(), self.class(class)?.parameters().to_vec()),
            MemberOwner::Impl(implementation) => {
                let head = self.implementation(implementation)?.head()?;

                (head.class().clone(), head.args().to_vec())
            },
        };
        let Ty::Fn { params, ret } = self.member_abi(member)? else {
            return None;
        };
        let receiver = Ty::Dict {
            class,
            args: receiver_args,
        };
        let own: Vec<Ty> = self
            .member_constraints(member)
            .unwrap_or_default()
            .iter()
            .map(dictionary_type)
            .collect();
        let mut dictionaries = Vec::with_capacity(1 + own.len());

        dictionaries.push(receiver);
        dictionaries.extend(own);

        Some(with_dictionaries(dictionaries, params, ret))
    }

    /// Records the shape of a data type, replacing what it had.
    pub fn insert_data(&mut self, data: EntityLoc<AdtLoc>, shape: DataTypes) -> Option<DataTypes> {
        self.datas.insert(data, shape)
    }

    /// The shape of a data type, if the surface holds one.
    pub fn data(&self, data: &EntityLoc<AdtLoc>) -> Option<&DataTypes> {
        self.datas.get(data)
    }

    /// The types of the surface, in the order the module declares them.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&EntityLoc, &Ty)> {
        self.types.iter()
    }

    /// The shapes of the data types of the surface, in the order the module declares them.
    pub fn datas(&self) -> impl ExactSizeIterator<Item = (&EntityLoc<AdtLoc>, &DataTypes)> {
        self.datas.iter()
    }

    /// Records the shape of a type alias, replacing what it had.
    pub fn insert_alias(
        &mut self,
        alias: EntityLoc<AliasLoc>,
        shape: AliasType,
    ) -> Option<AliasType> {
        self.aliases.insert(alias, shape)
    }

    /// The shape of a type alias, if the surface holds one.
    pub fn alias(&self, alias: &EntityLoc<AliasLoc>) -> Option<&AliasType> {
        self.aliases.get(alias)
    }

    /// The shapes of the aliases of the surface, in the order the module declares them.
    pub fn aliases(&self) -> impl ExactSizeIterator<Item = (&EntityLoc<AliasLoc>, &AliasType)> {
        self.aliases.iter()
    }

    /// Records the shape of a class, replacing what it had.
    pub fn insert_class(
        &mut self,
        class: EntityLoc<ClassLoc>,
        shape: ClassType,
    ) -> Option<ClassType> {
        self.classes.insert(class, shape)
    }

    /// The shape of a class, if the surface holds one.
    pub fn class(&self, class: &EntityLoc<ClassLoc>) -> Option<&ClassType> {
        self.classes.get(class)
    }

    /// The shapes of the classes of the surface, in the order the module declares them.
    pub fn classes(&self) -> impl ExactSizeIterator<Item = (&EntityLoc<ClassLoc>, &ClassType)> {
        self.classes.iter()
    }

    /// Records the shape of an impl, replacing what it had.
    pub fn insert_impl(
        &mut self,
        implementation: EntityLoc<ImplLoc>,
        shape: ImplType,
    ) -> Option<ImplType> {
        self.impls.insert(implementation, shape)
    }

    /// The shape of an impl, if the surface holds one.
    pub fn implementation(&self, implementation: &EntityLoc<ImplLoc>) -> Option<&ImplType> {
        self.impls.get(implementation)
    }

    /// The shapes of the impls of the surface, in the order the module declares them.
    pub fn impls(&self) -> impl ExactSizeIterator<Item = (&EntityLoc<ImplLoc>, &ImplType)> {
        self.impls.iter()
    }

    /// Records the type of a class or impl member, replacing what it had.
    pub fn insert_member(&mut self, member: MemberLoc, ty: Ty) -> Option<Ty> {
        self.members.insert(member, ty)
    }

    /// The type of a class or impl member, if the surface holds one.
    pub fn member(&self, member: &MemberLoc) -> Option<&Ty> {
        self.members.get(member)
    }

    /// The member types of the surface, in the order the module declares them.
    pub fn members(&self) -> impl ExactSizeIterator<Item = (&MemberLoc, &Ty)> {
        self.members.iter()
    }

    /// Records the type a member crosses the ABI as when a dictionary holds it, replacing what
    /// it had: the type the class declares, with the class's parameters ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub fn insert_member_abi(&mut self, member: MemberLoc, ty: Ty) -> Option<Ty> {
        self.member_abis.insert(member, ty)
    }

    /// The type a member crosses the ABI as when a dictionary holds it, if the surface holds
    /// one.
    pub fn member_abi(&self, member: &MemberLoc) -> Option<&Ty> {
        self.member_abis.get(member)
    }

    /// The surface with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// The shapes keep their order, so two compilations of one surface map it the same way.
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        let mut mapped = Self::new();

        for (entity, ty) in &self.types {
            mapped.types.insert(entity.clone(), f(ty));
        }

        for (data, shape) in &self.datas {
            mapped.datas.insert(data.clone(), shape.map_types(&mut *f));
        }

        for (alias, shape) in &self.aliases {
            mapped
                .aliases
                .insert(alias.clone(), shape.map_types(&mut *f));
        }

        for (class, shape) in &self.classes {
            mapped
                .classes
                .insert(class.clone(), shape.map_types(&mut *f));
        }

        for (implementation, shape) in &self.impls {
            mapped
                .impls
                .insert(implementation.clone(), shape.map_types(&mut *f));
        }

        for (member, ty) in &self.members {
            mapped.members.insert(member.clone(), f(ty));
        }

        for (member, ty) in &self.member_abis {
            mapped.member_abis.insert(member.clone(), f(ty));
        }

        for (entity, constraints) in &self.constraints {
            mapped.constraints.insert(
                entity.clone(),
                constraints
                    .iter()
                    .map(|constraint| constraint.map_args(&mut *f))
                    .collect(),
            );
        }

        mapped.constraint_names.clone_from(&self.constraint_names);

        for (member, constraints) in &self.member_constraints {
            mapped.member_constraints.insert(
                member.clone(),
                constraints
                    .iter()
                    .map(|constraint| constraint.map_args(&mut *f))
                    .collect(),
            );
        }

        mapped
            .member_constraint_names
            .clone_from(&self.member_constraint_names);

        for (entity, equations) in &self.constraint_equations {
            mapped.constraint_equations.insert(
                entity.clone(),
                equations
                    .iter()
                    .map(|equation| equation.map_types(&mut *f))
                    .collect(),
            );
        }

        for (member, equations) in &self.member_constraint_equations {
            mapped.member_constraint_equations.insert(
                member.clone(),
                equations
                    .iter()
                    .map(|equation| equation.map_types(&mut *f))
                    .collect(),
            );
        }

        mapped
            .entity_parameter_kinds
            .clone_from(&self.entity_parameter_kinds);
        mapped
            .member_parameter_kinds
            .clone_from(&self.member_parameter_kinds);

        mapped
    }

    /// Records the constraints a function binds.
    pub fn insert_constraints(
        &mut self,
        entity: EntityLoc,
        constraints: Vec<crate::ClassApplication>,
    ) {
        self.constraints.insert(entity, constraints);
    }

    /// The constraints a function binds, in the order it declares them.
    pub fn constraints(&self, entity: &EntityLoc) -> Option<&[crate::ClassApplication]> {
        self.constraints.get(entity).map(Vec::as_slice)
    }

    /// Records the names of the binders of the constraints of a function.
    pub fn insert_constraint_names(&mut self, entity: EntityLoc, names: Vec<Name>) {
        self.constraint_names.insert(entity, names);
    }

    /// The names of the binders of the constraints of a function, in the order it declares
    /// them.
    ///
    /// A named entry at a call names one of these ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    pub fn constraint_names(&self, entity: &EntityLoc) -> Option<&[Name]> {
        self.constraint_names.get(entity).map(Vec::as_slice)
    }

    /// Records the constraints a class or impl member binds.
    pub fn insert_member_constraints(
        &mut self,
        member: MemberLoc,
        constraints: Vec<crate::ClassApplication>,
    ) {
        self.member_constraints.insert(member, constraints);
    }

    /// The constraints a class or impl member binds.
    pub fn member_constraints(&self, member: &MemberLoc) -> Option<&[crate::ClassApplication]> {
        self.member_constraints.get(member).map(Vec::as_slice)
    }

    /// Records the names of the binders of the constraints of a member.
    pub fn insert_member_constraint_names(&mut self, member: MemberLoc, names: Vec<Name>) {
        self.member_constraint_names.insert(member, names);
    }

    /// The names of the binders of the constraints of a member, in the order it declares them.
    pub fn member_constraint_names(&self, member: &MemberLoc) -> Option<&[Name]> {
        self.member_constraint_names.get(member).map(Vec::as_slice)
    }

    /// Records the associated-type equations a function ascribes ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn insert_constraint_equations(
        &mut self,
        entity: EntityLoc,
        equations: Vec<ConstraintEquation>,
    ) {
        self.constraint_equations.insert(entity, equations);
    }

    /// The associated-type equations a function ascribes, in the order it writes them.
    pub fn constraint_equations(&self, entity: &EntityLoc) -> Option<&[ConstraintEquation]> {
        self.constraint_equations.get(entity).map(Vec::as_slice)
    }

    /// Records the associated-type equations a member ascribes.
    pub fn insert_member_constraint_equations(
        &mut self,
        member: MemberLoc,
        equations: Vec<ConstraintEquation>,
    ) {
        self.member_constraint_equations.insert(member, equations);
    }

    /// The associated-type equations a member ascribes, in the order it writes them.
    pub fn member_constraint_equations(&self, member: &MemberLoc) -> Option<&[ConstraintEquation]> {
        self.member_constraint_equations
            .get(member)
            .map(Vec::as_slice)
    }

    /// The associated-type equations the declaration of a body ascribes, in order.
    pub fn equations_of(&self, owner: &BodyEntityLoc) -> &[ConstraintEquation] {
        match &owner.item {
            BodyLoc::Function(loc) => {
                self.constraint_equations(&EntityLoc {
                    module: owner.module,
                    item: ItemLoc::Function(loc.clone()),
                })
                .unwrap_or_default()
            },
            BodyLoc::Const(_) => &[],
            BodyLoc::Member(member) => self.member_constraint_equations(member).unwrap_or_default(),
        }
    }

    /// The dictionaries a member body receives as assumptions, in the order the check numbers
    /// them: the context of the impl the member belongs to, then the constraints the member
    /// itself binds ([ADR-0037]).
    ///
    /// The context of an impl is not a hidden parameter of the member: it is the tail of the
    /// dictionary the member is called with, after the class's own fields ([ADR-0040]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub fn member_assumptions(&self, member: &MemberLoc) -> Vec<crate::ClassApplication> {
        let mut assumptions = match &member.owner {
            MemberOwner::Class(class) => {
                self.class(class)
                    .map(|shape| shape.superclasses().to_vec())
                    .unwrap_or_default()
            },
            MemberOwner::Impl(implementation) => {
                self.implementation(implementation)
                    .map(|shape| shape.constraints().to_vec())
                    .unwrap_or_default()
            },
        };

        assumptions.extend(
            self.member_constraints(member)
                .unwrap_or_default()
                .iter()
                .cloned(),
        );

        assumptions
    }

    /// How many entities of the module have a type.
    pub fn len(&self) -> usize {
        self.types.len()
    }

    /// Whether the module declares no entity with a type.
    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }
}

/// The type a class application crosses the ABI as: a dictionary of one class applied to its
/// arguments ([ADR-0040]).
///
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn dictionary_type(application: &crate::ClassApplication) -> Ty {
    Ty::Dict {
        class: application.class().clone(),
        args: application.args().to_vec(),
    }
}

/// A function type with the hidden dictionaries before the written parameters.
fn with_dictionaries(dictionaries: Vec<Ty>, params: &[Ty], ret: &Ty) -> Ty {
    let mut all = dictionaries;

    all.extend_from_slice(params);

    Ty::function(all, ret.clone())
}

impl std::fmt::Display for ModuleTypes {
    /// The surface as a reader of a dump reads it, one entity per line:
    /// `fun double: (Int) -> Int`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut first = true;

        for (entity, ty) in &self.types {
            if !first {
                f.write_str("\n")?;
            }
            first = false;

            let name = entity
                .item
                .name()
                .map_or_else(|| format!("{:?}", entity.item), ToString::to_string);

            write!(f, "{} {name}: {ty}", entity.item.kind().keyword())?;
        }

        for (class, shape) in &self.classes {
            if !first {
                f.write_str("\n")?;
            }
            first = false;

            let name = class
                .item
                .name()
                .map_or_else(|| format!("{:?}", class.item), ToString::to_string);

            write!(f, "class {name}")?;

            for kind in shape.parameter_kinds() {
                write!(f, "\n  parameter: {kind}")?;
            }

            for superclass in shape.superclasses() {
                write!(f, "\n  superclass: {superclass}")?;
            }

            for assoc in shape.associates() {
                write!(f, "\n  assoc {name:?}", name = assoc.assoc().item.name)?;

                if let Some(body) = assoc.body() {
                    write!(f, " = {body}")?;
                }
            }

            for method in shape.methods() {
                write!(f, "\n  member {:?}: {}", method.member().name, method.ty())?;

                if method.has_default() {
                    f.write_str(" [default]")?;
                }
            }

            if let Some(required) = shape.required() {
                write!(f, "\n  required: {required}")?;
            }
        }

        for (implementation, shape) in &self.impls {
            if !first {
                f.write_str("\n")?;
            }
            first = false;

            let name = implementation
                .item
                .name()
                .map_or_else(|| format!("{:?}", implementation.item), ToString::to_string);

            write!(f, "impl {name}")?;

            if shape.is_explicit() {
                f.write_str(" [explicit]")?;
            }

            if let Some(head) = shape.head() {
                write!(f, ": {head}")?;
            }

            for constraint in shape.constraints() {
                write!(f, "\n  context: {constraint}")?;
            }

            for equation in shape.equations() {
                write!(
                    f,
                    "\n  equation {name:?} = {ty}",
                    name = equation.assoc().item.name,
                    ty = equation.ty(),
                )?;
            }
        }

        Ok(())
    }
}

impl std::fmt::Display for crate::ClassApplication {
    /// The application as a reader of a dump reads it: `Eq[Int]`, `Index[List[a], Int]`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = self
            .class()
            .item
            .name()
            .map_or_else(|| format!("{:?}", self.class().item), ToString::to_string);

        write!(f, "{name}[")?;

        for (index, arg) in self.args().iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }

            write!(f, "{arg}")?;
        }

        f.write_str("]")
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, AdtLoc, Attributes, EntityData, EntityLoc, FunctionData, ItemLoc, ItemSyntaxLoc,
        ItemTree, ItemTreeBuilder, ModuleId, Name, PathRoot, PlainPath, PlainPathId, Visibility,
    };
    use mlkc_vfs::FileId;

    use super::{ModuleTypes, Ty};

    /// A module that declares a data type `Int` and a function `double`.
    fn module() -> ItemTree {
        let mut builder = ItemTreeBuilder::new(
            ModuleId(FileId::from_raw(0)),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
        );
        builder.declare(
            Some(Name::new("Int")),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("double")),
            EntityData::Function(FunctionData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..FunctionData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        builder.finish()
    }

    /// The data type `Int` of the module, and the name of the function `double`.
    fn entities(tree: &ItemTree) -> (EntityLoc<AdtLoc>, EntityLoc) {
        let mut int = None;
        let mut double = None;

        for (item, _) in tree.entities() {
            let entity = EntityLoc {
                module: tree.module(),
                item: item.clone(),
            };

            match item {
                ItemLoc::Adt(_) => {
                    int = Some(EntityLoc {
                        module: tree.module(),
                        item: AdtLoc::try_from(item).expect("a data type"),
                    })
                },
                ItemLoc::Function(_) if double.is_none() => double = Some(entity),
                _ => {},
            }
        }

        (int.expect("a data type"), double.expect("a function"))
    }

    #[test]
    fn a_surface_holds_the_types_of_a_module_by_name_and_reads_as_lines() {
        let tree = module();
        let (int, double) = entities(&tree);

        let mut types = ModuleTypes::new();
        assert!(types.is_empty());
        assert_eq!(types.get(&double), None);

        types.insert(
            double.clone(),
            Ty::function(vec![Ty::adt(int.clone())], Ty::adt(int.clone())),
        );

        assert_eq!(
            types.get(&double),
            Some(&Ty::function(
                vec![Ty::adt(int.clone())],
                Ty::adt(int.clone())
            ))
        );
        assert_eq!(types.len(), 1);
        assert_eq!(types.iter().count(), 1);
        assert_eq!(types.to_string(), "fun double: (Int) -> Int");
    }
}
