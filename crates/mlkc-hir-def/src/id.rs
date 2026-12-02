//! The identity of a module-level entity: its kind, its name, and its id.
//!
//! The kinds are declared once, in `crate::macros`, and the families that have
//! to agree with them are generated from that list; what is written here is the part
//! that is not a function of the list: module ids, the shared data of a name,
//! the subsets the language defines, and the ids of the entities inside a body.

use std::fmt;

use mlkc_la_arena::{ArenaIndex, ArenaToken, Idx, RawIdx};
use mlkc_vfs::FileId;

use crate::{
    body::{LocalAdtData, LocalConstData, LocalFunctionData, LocalImplData},
    item_tree::Entity,
    macros::{define_identity_family, for_each_item_kind},
    name::Name,
};

/// A module, named by its file.
///
/// The VFS interns a path into a [`FileId`] once and never reuses it,
/// and the path itself is the canonical form of the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleId(pub FileId);

/// The part of a name that every kind of entity shares.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemLocData {
    pub(crate) name: Option<Name>,
    pub(crate) disambiguator: u32,
}

impl ItemLocData {
    /// The name the entity was declared under,
    /// or `None` for an entity with no name of its own, such as an `impl`.
    pub fn name(&self) -> Option<&Name> {
        self.name.as_ref()
    }

    /// Which entity of this kind and name this is, counted from the start of the module.
    ///
    /// Zero unless the name is duplicated, which is an error that still has to be nameable.
    pub fn disambiguator(&self) -> u32 {
        self.disambiguator
    }
}

/// A name of an entity inside its owner.
///
/// Implemented by the name of every kind and by the erased [`ItemLoc`],
/// so that code that does not care about the kind never matches on one.
pub trait ItemLocLike {
    /// The part of the name every kind shares.
    fn data(&self) -> &ItemLocData;

    /// The kind of the entity the name denotes.
    fn kind(&self) -> ItemKind;

    /// The name the entity was declared under.
    fn name(&self) -> Option<&Name> {
        self.data().name()
    }

    /// Which entity of this kind and name this is.
    fn disambiguator(&self) -> u32 {
        self.data().disambiguator()
    }
}

for_each_item_kind!(define_identity_family);

/// A name or an id of one kind, used where another kind is expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrongKind {
    /// The kind the position wanted.
    pub expected: ItemKind,
    /// The kind the value has.
    pub found: ItemKind,
}

impl fmt::Display for WrongKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected `{}`, found `{}`", self.expected, self.found)
    }
}

impl std::error::Error for WrongKind {}

/// The name of an entity in the project: the module, and the name inside it.
///
/// The order is `(kind, text of the name, disambiguator)` inside a module
/// and the module is the outermost key, so a structure keyed by an entity name
/// iterates the same way in every process.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityLoc<I = ItemLoc> {
    /// The module that declares the entity.
    pub module: ModuleId,
    /// The name of the entity inside that module.
    pub item: I,
}

impl<I> EntityLoc<I> {
    /// The module that declares the entity.
    pub fn module(&self) -> ModuleId {
        self.module
    }

    /// The name of the entity inside its module.
    pub fn item(&self) -> &I {
        &self.item
    }
}

/// The name of an entity that owns a body, in the project.
pub type BodyEntityLoc = EntityLoc<BodyLoc>;

impl EntityLoc<BodyLoc> {
    /// The entity the body belongs to, if it is a module entity.
    pub fn entity(&self) -> Option<EntityLoc> {
        let item = self.item.item()?;

        Some(EntityLoc {
            module: self.module,
            item,
        })
    }

    /// The item a host marks for the body: the entity itself, or the class or the impl a
    /// method belongs to.
    pub fn place_item(&self) -> ItemLoc {
        self.item.item().unwrap_or_else(|| {
            let BodyLoc::Member(member) = &self.item else {
                unreachable!("a body that is not an item and not a member is not a body");
            };

            match &member.owner {
                MemberOwner::Class(loc) => ItemLoc::Class(loc.item.clone()),
                MemberOwner::Impl(loc) => ItemLoc::Impl(loc.item.clone()),
            }
        })
    }

    /// What declares the type variables the body sees.
    ///
    /// A function or a constant owns its parameters; a method's own parameters are owned by the
    /// member, and the parameters of the class or the impl are owned by it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn var_owner(&self) -> crate::type_ref::TypeVarOwner {
        match &self.item {
            BodyLoc::Function(loc) => {
                crate::type_ref::TypeVarOwner::Entity(EntityLoc {
                    module: self.module,
                    item: ItemLoc::Function(loc.clone()),
                })
            },
            BodyLoc::Const(loc) => {
                crate::type_ref::TypeVarOwner::Entity(EntityLoc {
                    module: self.module,
                    item: ItemLoc::Const(loc.clone()),
                })
            },
            BodyLoc::Member(member) => crate::type_ref::TypeVarOwner::Member(member.clone()),
        }
    }
}

impl TryFrom<EntityLoc> for BodyEntityLoc {
    type Error = WrongKind;

    fn try_from(loc: EntityLoc) -> Result<Self, Self::Error> {
        Ok(Self {
            module: loc.module,
            item: loc.item.try_into()?,
        })
    }
}

/// The name of an entity that owns a body.
///
/// The language decides which kinds those are, and the variant order follows
/// the order of [`ItemKind`], so that the two orders agree.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BodyLoc {
    /// A function.
    Function(FunctionLoc),
    /// A constant.
    Const(ConstLoc),
    /// A method of a class or of an impl ([ADR-0038]).
    ///
    /// A member body is identified by its owner and its name, never by a module item: the
    /// method has no name of its own in the module's namespaces.
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    Member(MemberLoc),
}

impl ItemLocLike for BodyLoc {
    fn data(&self) -> &ItemLocData {
        match self {
            Self::Function(loc) => loc.data(),
            Self::Const(loc) => loc.data(),
            Self::Member(loc) => loc.data(),
        }
    }

    fn kind(&self) -> ItemKind {
        match self {
            Self::Function(_) => ItemKind::Function,
            Self::Const(_) => ItemKind::Const,
            // A member that owns a body is a method, and a method is a function of its class or
            // of its impl; the kind of the body is the kind a reader of the body reads.
            Self::Member(_) => ItemKind::Function,
        }
    }
}

impl BodyLoc {
    /// The item the body belongs to, if the owner is a module entity.
    ///
    /// A member is not a module item: its owner is the class or the impl it belongs to.
    pub fn item(&self) -> Option<ItemLoc> {
        match self {
            Self::Function(loc) => Some(ItemLoc::Function(loc.clone())),
            Self::Const(loc) => Some(ItemLoc::Const(loc.clone())),
            Self::Member(_) => None,
        }
    }
}

impl std::fmt::Debug for BodyLoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Function(loc) => std::fmt::Debug::fmt(loc, f),
            Self::Const(loc) => std::fmt::Debug::fmt(loc, f),
            Self::Member(loc) => {
                let (kind, owner) = match &loc.owner {
                    MemberOwner::Class(owner) => ("class", owner.item.name()),
                    MemberOwner::Impl(owner) => ("impl", owner.item.name()),
                };

                match owner {
                    Some(owner) => write!(f, "member {kind} {owner:?}::{name:?}", name = loc.name),
                    None => write!(f, "member {kind} <anon>::{name:?}", name = loc.name),
                }
            },
        }
    }
}

impl From<FunctionLoc> for BodyLoc {
    fn from(loc: FunctionLoc) -> Self {
        Self::Function(loc)
    }
}

impl From<ConstLoc> for BodyLoc {
    fn from(loc: ConstLoc) -> Self {
        Self::Const(loc)
    }
}

impl TryFrom<ItemLoc> for BodyLoc {
    type Error = WrongKind;

    fn try_from(loc: ItemLoc) -> Result<Self, Self::Error> {
        match loc {
            ItemLoc::Function(loc) => Ok(Self::Function(loc)),
            ItemLoc::Const(loc) => Ok(Self::Const(loc)),
            other => {
                Err(WrongKind {
                    expected: ItemKind::Function,
                    found: other.kind(),
                })
            },
        }
    }
}

impl TryFrom<BodyLoc> for FunctionLoc {
    type Error = WrongKind;

    fn try_from(loc: BodyLoc) -> Result<Self, Self::Error> {
        match loc {
            BodyLoc::Function(loc) => Ok(loc),
            other => {
                Err(WrongKind {
                    expected: ItemKind::Function,
                    found: other.kind(),
                })
            },
        }
    }
}

impl TryFrom<BodyLoc> for ConstLoc {
    type Error = WrongKind;

    fn try_from(loc: BodyLoc) -> Result<Self, Self::Error> {
        match loc {
            BodyLoc::Const(loc) => Ok(loc),
            other => {
                Err(WrongKind {
                    expected: ItemKind::Const,
                    found: other.kind(),
                })
            },
        }
    }
}

/// The id of a module-level entity that owns a body.
///
/// The subset the language defines, as an id inside one item tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModuleDefWithBodyId {
    /// A function.
    Function(ModuleFunctionId),
    /// A constant.
    Const(ModuleConstId),
}

impl ModuleDefWithBodyId {
    /// The kind of the entity.
    pub fn kind(&self) -> ItemKind {
        match self {
            Self::Function(_) => ItemKind::Function,
            Self::Const(_) => ItemKind::Const,
        }
    }
}

impl From<ModuleFunctionId> for ModuleDefWithBodyId {
    fn from(id: ModuleFunctionId) -> Self {
        Self::Function(id)
    }
}

impl From<ModuleConstId> for ModuleDefWithBodyId {
    fn from(id: ModuleConstId) -> Self {
        Self::Const(id)
    }
}

/// The name of a type pattern, which is generated for a data type rather than declared.
///
/// A type pattern has no name of its own: its identity is the data type it views, and its
/// name is the name of the type. It is not a value and not a constructor ([ADR-0035],
/// [ADR-0038]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypePatternLoc {
    /// The data type the pattern views.
    pub data: EntityLoc<AdtLoc>,
}

/// A constructor of a data type.
///
/// The name is the constructor's own name and is stable across a reordering of the
/// constructors; renaming the constructor changes it ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConstructorLoc {
    /// The data type the constructor belongs to ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub data: AdtRef,
    /// The name the constructor is declared under.
    pub name: Name,
    /// Which constructor of this name this is, counted from the start of the declaration.
    ///
    /// Zero unless the name is duplicated, which is an error that still has to be nameable.
    pub disambiguator: u32,
}

impl ConstructorLoc {
    /// The name of the first constructor of `data` written under `name`.
    pub fn new(data: impl Into<AdtRef>, name: Name) -> Self {
        Self {
            data: data.into(),
            name,
            disambiguator: 0,
        }
    }
}

/// A selector of a total label of a data type: `T::label`.
///
/// A selector is a value of the data type's namespace, generated for a label the header does
/// not declare, and identified by the data type and the label ([ADR-0035], [ADR-0038]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SelectorLoc {
    /// The data type the label belongs to ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub data: AdtRef,
    /// The label the selector reads.
    pub label: Name,
}

/// A field of a data type, as the identity of the declaration it is.
///
/// A header field is declared once at the data level, and an own field belongs to one
/// constructor: a named own field is identified by its label, and a positional one by its
/// position ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldLoc {
    /// A header field, declared once for the data type.
    Header {
        /// The data type that declares the field.
        data: EntityLoc<AdtLoc>,
        /// The label the field is declared under.
        label: Name,
    },
    /// A field of one constructor's own list.
    Own {
        /// The constructor that declares the field.
        constructor: ConstructorLoc,
        /// The field inside the constructor.
        field: OwnFieldLoc,
    },
}

/// The identity of an own field inside its constructor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OwnFieldLoc {
    /// A field declared under a label.
    Named(Name),
    /// A field declared by its position in the constructor's own list.
    Positional(u32),
}

/// What owns a member of a class or of an impl.
///
/// A class and an impl are both namespaces of members, and a member's identity is the owner,
/// its name, and its disambiguator ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemberOwner {
    /// A class of a module.
    Class(EntityLoc<ClassLoc>),
    /// An impl of a module.
    Impl(EntityLoc<ImplLoc>),
}

/// The name of a class or impl member inside its owner.
///
/// The name is stable in the owner: reordering the members does not change it, and renaming
/// one changes it ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemberLoc {
    /// The class or impl the member belongs to.
    pub owner: MemberOwner,
    /// The name the member is declared under.
    pub name: Name,
    /// Which member of this name this is, counted from the start of the declaration.
    ///
    /// Zero unless the name is duplicated, which is an error that still has to be nameable.
    pub disambiguator: u32,
    /// The name as a body reads it: the part every kind of name shares.
    data: ItemLocData,
}

impl MemberLoc {
    /// The first member of `owner` written under `name`.
    pub fn new(owner: MemberOwner, name: Name) -> Self {
        Self::with_disambiguator(owner, name, 0)
    }

    /// The member of `owner` under `name`, at the disambiguator it is declared at.
    pub fn with_disambiguator(owner: MemberOwner, name: Name, disambiguator: u32) -> Self {
        let data = ItemLocData {
            name: Some(name.clone()),
            disambiguator,
        };

        Self {
            owner,
            name,
            disambiguator,
            data,
        }
    }

    /// The part of the name every kind of name shares.
    pub fn data(&self) -> &ItemLocData {
        &self.data
    }
}

/// An associated type of a class.
///
/// A superclass projection names the superclass's associated type, never a new entity
/// ([ADR-0036], [ADR-0038]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssocLoc {
    /// The class the associated type belongs to.
    pub class: EntityLoc<ClassLoc>,
    /// The name the associated type is declared under.
    pub name: Name,
    /// Which associated type of this name this is, counted from the start of the declaration.
    pub disambiguator: u32,
}

impl AssocLoc {
    /// The first associated type of `class` written under `name`.
    pub fn new(class: EntityLoc<ClassLoc>, name: Name) -> Self {
        Self {
            class,
            name,
            disambiguator: 0,
        }
    }
}

/// What a path written where a value belongs denotes.
///
/// A value path names an entity of a module, a constructor of a data type, or a selector of
/// a total label; what it denotes is decided once, by the check, and read by the lowering
/// ([ADR-0035], [ADR-0038]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueMember {
    /// A function or a constant of a module.
    Entity(EntityLoc),
    /// A constructor of a data type.
    Constructor(ConstructorLoc),
    /// A selector of a total label of a data type.
    Selector(SelectorLoc),
    /// A method of the enclosing class or impl, which a member body names directly.
    Member(MemberLoc),
    /// A member of a class a constraint binder holds ([ADR-0037]): the `show` of
    /// `show-a::show(x)`, where `show-a` is a binder of the enclosing declaration.
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    Binder {
        /// The binder, by its place in the declaration's constraints.
        binder: usize,
        /// The method of the class the binder is for.
        member: MemberLoc,
        /// The superclass of the binder's class the method belongs to, by its place among the
        /// class's superclasses; `None` for a method of the class itself ([ADR-0036]).
        ///
        /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
        superclass: Option<u32>,
    },
}

/// What a path written where a pattern belongs denotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternMember {
    /// A constructor of a data type.
    Constructor(ConstructorLoc),
    /// The generated type pattern of a data type.
    TypePattern(TypePatternLoc),
}

/// The id of a function declared inside one body.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalFunctionId(pub(crate) Idx<LocalFunctionData>);

impl std::fmt::Debug for LocalFunctionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fun#{}", self.0.index())
    }
}

impl LocalFunctionId {
    /// The place of the function in the arena of the body that declares it.
    pub const fn index(self) -> usize {
        self.0.index()
    }
}

impl ArenaIndex for LocalFunctionId {
    fn into_raw(self) -> RawIdx {
        self.0.into_raw()
    }

    fn from_raw(index: RawIdx, token: ArenaToken) -> Self {
        Self(<Idx<LocalFunctionData> as ArenaIndex>::from_raw(
            index, token,
        ))
    }
}

/// The id of a constant declared inside one body.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalConstId(pub(crate) Idx<LocalConstData>);

impl std::fmt::Debug for LocalConstId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "const#{}", self.0.index())
    }
}

impl ArenaIndex for LocalConstId {
    fn into_raw(self) -> RawIdx {
        self.0.into_raw()
    }

    fn from_raw(index: RawIdx, token: ArenaToken) -> Self {
        Self(<Idx<LocalConstData> as ArenaIndex>::from_raw(index, token))
    }
}

/// The id of an impl declared inside one body ([ADR-0038]).
///
/// A local impl is not a module entity: it is visible in the `local` block that declares it,
/// and its identity is the body and the place inside it.
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalImplId(pub(crate) Idx<LocalImplData>);

impl std::fmt::Debug for LocalImplId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "impl#{}", self.0.index())
    }
}

impl LocalImplId {
    /// The place of the impl in the arena of the body that declares it.
    pub const fn index(self) -> usize {
        self.0.index()
    }
}

impl ArenaIndex for LocalImplId {
    fn into_raw(self) -> RawIdx {
        self.0.into_raw()
    }

    fn from_raw(index: RawIdx, token: ArenaToken) -> Self {
        Self(<Idx<LocalImplData> as ArenaIndex>::from_raw(index, token))
    }
}

/// The id of a member of an impl declared inside one body ([ADR-0038]).
///
/// A member is identified by its impl and its place in the declaration: a local impl is not
/// reordered by anything that reaches an output, and its members are the ones it writes.
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalMemberId {
    owner: LocalImplId,
    index: u32,
}

impl LocalMemberId {
    /// A member of `owner` at `index` in the order the impl declares its members.
    pub const fn new(owner: LocalImplId, index: u32) -> Self {
        Self { owner, index }
    }

    /// The impl the member belongs to.
    pub const fn owner(self) -> LocalImplId {
        self.owner
    }

    /// The place of the member in the order the impl declares them.
    pub const fn index(self) -> u32 {
        self.index
    }
}

impl std::fmt::Debug for LocalMemberId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "impl#{}::m#{}", self.owner.index(), self.index)
    }
}

/// The id of a data type declared inside one body ([ADR-0035], [ADR-0038]).
///
/// A local data type has no interface: it is visible in the `local` block that declares it,
/// and its identity is the body and the place inside it.
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalAdtId(pub(crate) Idx<LocalAdtData>);

impl std::fmt::Debug for LocalAdtId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "data#{}", self.0.index())
    }
}

impl LocalAdtId {
    /// The place of the data type in the arena of the body that declares it.
    pub const fn index(self) -> usize {
        self.0.index()
    }
}

impl ArenaIndex for LocalAdtId {
    fn into_raw(self) -> RawIdx {
        self.0.into_raw()
    }

    fn from_raw(index: RawIdx, token: ArenaToken) -> Self {
        Self(<Idx<LocalAdtData> as ArenaIndex>::from_raw(index, token))
    }
}

/// A data type a type names: one of a module, or one declared inside a body ([ADR-0034]).
///
/// A module data type is named by its entity; a local one only inside the body that declares
/// it, and never in an interface ([ADR-0035]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdtRef {
    /// A data type of a module.
    Module(EntityLoc<AdtLoc>),
    /// A data type declared inside a body.
    Local(LocalAdtId),
}

impl AdtRef {
    /// Whether this is the given data type of a module.
    pub fn is(&self, adt: &EntityLoc<AdtLoc>) -> bool {
        matches!(self, Self::Module(own) if own == adt)
    }

    /// The module of the data type, where it has one.
    pub fn module(&self) -> Option<ModuleId> {
        match self {
            Self::Module(adt) => Some(adt.module),
            Self::Local(_) => None,
        }
    }

    /// The owner of the type variables a parameter of the data type is.
    pub fn var_owner(&self) -> crate::type_ref::TypeVarOwner {
        match self {
            Self::Module(adt) => {
                crate::type_ref::TypeVarOwner::Entity(EntityLoc::from(adt.clone()))
            },
            Self::Local(id) => crate::type_ref::TypeVarOwner::Local(LocalDefId::Data(*id)),
        }
    }
}

impl std::fmt::Debug for AdtRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Module(adt) => std::fmt::Debug::fmt(adt, f),
            Self::Local(id) => std::fmt::Debug::fmt(id, f),
        }
    }
}

impl From<EntityLoc<AdtLoc>> for AdtRef {
    fn from(adt: EntityLoc<AdtLoc>) -> Self {
        Self::Module(adt)
    }
}

impl From<LocalAdtId> for AdtRef {
    fn from(id: LocalAdtId) -> Self {
        Self::Local(id)
    }
}

/// The id of an entity declared inside one body, whatever its kind.
///
/// A local entity has no name of its own:
/// it is not observable outside its owner, and the identity of the enclosing body
/// already pins every position inside it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocalDefId {
    /// A function.
    Function(LocalFunctionId),
    /// A constant.
    Const(LocalConstId),
    /// A data type declared in a `local` block ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    Data(LocalAdtId),
    /// An impl declared in a `local` block ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    Impl(LocalImplId),
}

impl LocalDefId {
    /// The kind of the entity.
    pub fn kind(&self) -> ItemKind {
        match self {
            Self::Function(_) => ItemKind::Function,
            Self::Const(_) => ItemKind::Const,
            Self::Data(_) => ItemKind::Adt,
            Self::Impl(_) => ItemKind::Impl,
        }
    }
}

impl std::fmt::Debug for LocalDefId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Function(id) => std::fmt::Debug::fmt(id, f),
            Self::Const(id) => std::fmt::Debug::fmt(id, f),
            Self::Data(id) => std::fmt::Debug::fmt(id, f),
            Self::Impl(id) => std::fmt::Debug::fmt(id, f),
        }
    }
}

impl From<LocalFunctionId> for LocalDefId {
    fn from(id: LocalFunctionId) -> Self {
        Self::Function(id)
    }
}

impl From<LocalConstId> for LocalDefId {
    fn from(id: LocalConstId) -> Self {
        Self::Const(id)
    }
}

impl From<LocalAdtId> for LocalDefId {
    fn from(id: LocalAdtId) -> Self {
        Self::Data(id)
    }
}

impl From<LocalImplId> for LocalDefId {
    fn from(id: LocalImplId) -> Self {
        Self::Impl(id)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{AdtLoc, BodyLoc, ConstLoc, FunctionLoc, ItemKind, ItemLoc, ItemLocData, Name};

    fn function(name: &str, disambiguator: u32) -> FunctionLoc {
        FunctionLoc(ItemLocData {
            name: Some(Name::new(name)),
            disambiguator,
        })
    }

    fn constant(name: &str) -> ConstLoc {
        ConstLoc(ItemLocData {
            name: Some(Name::new(name)),
            disambiguator: 0,
        })
    }

    fn adt(name: &str) -> AdtLoc {
        AdtLoc(ItemLocData {
            name: Some(Name::new(name)),
            disambiguator: 0,
        })
    }

    #[test]
    fn a_typed_name_widens_into_an_erased_one() {
        let loc = function("foo", 0);

        assert_eq!(ItemLoc::from(loc.clone()), ItemLoc::Function(loc));
    }

    #[test]
    fn narrowing_a_name_of_another_kind_fails_loudly() {
        let error = FunctionLoc::try_from(ItemLoc::from(adt("foo"))).unwrap_err();

        assert_eq!(error.expected, ItemKind::Function);
        assert_eq!(error.found, ItemKind::Adt);
        assert_eq!(error.to_string(), "expected `Function`, found `Adt`");
    }

    #[test]
    fn an_erased_name_is_looked_up_by_a_widened_one() {
        let loc = function("foo", 0);
        let mut map = HashMap::new();
        map.insert(ItemLoc::from(loc.clone()), "the entity");

        assert_eq!(map.get(&loc.into()), Some(&"the entity"));
    }

    #[test]
    fn the_orders_of_the_forms_agree() {
        let function = BodyLoc::from(function("foo", 0));
        let const_ = BodyLoc::from(constant("foo"));

        assert!(ItemKind::Function < ItemKind::Const);
        assert!(function < const_);
        assert!(
            function.item().expect("a function is an item")
                < const_.item().expect("a constant is an item")
        );
    }

    #[test]
    fn a_duplicated_name_is_disambiguated() {
        assert_ne!(function("foo", 0), function("foo", 1));
        assert!(function("foo", 0) < function("foo", 1));
    }
}
