//! The surface of one module: its entities, their names, and their data.

use std::fmt;

use mlkc_la_arena::{Arena, Idx};
use rustc_hash::FxHashMap;

use crate::{
    def_map::{LocalScope, LocalTarget},
    id::{
        AdtLoc, AliasLoc, BodyLoc, ClassLoc, ConstLoc, EntityLoc, FunctionLoc, ImplLoc, ItemKind,
        ItemLoc, ItemLocLike, ModuleAdtId, ModuleAliasId, ModuleClassId, ModuleConstId,
        ModuleDefId, ModuleDefWithBodyId, ModuleFunctionId, ModuleId, ModuleImplId, ModuleUseId,
        UseLoc,
    },
    item_data::{
        AdtData, AliasData, ClassData, ConstData, EntityData, FunctionData, ImplData,
        ModuleAttributes, UseData, Visibility,
    },
    macros::{define_entity_accessors, for_each_item_kind},
    name::Name,
    path::PlainPathId,
    prelude::PreludeImport,
    project_graph::ProjectId,
};

/// Where an entity is in the module's syntax.
///
/// A path of child slots from the module root: the first index selects a child of the root,
/// the next selects a child of that node, and so on.
/// It is deliberately not a text range and not a count of the nodes of the file:
/// an edit inside one body must not move another entity,
/// or every revision of a comment would change what every entity is called.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemSyntaxLoc {
    slots: Vec<u32>,
}

impl ItemSyntaxLoc {
    /// The module itself.
    pub const fn root() -> Self {
        Self { slots: Vec::new() }
    }

    /// The child in `slot` of this node.
    pub fn child(&self, slot: u32) -> Self {
        let mut slots = self.slots.clone();
        slots.push(slot);
        Self { slots }
    }

    /// Appends a slot in place.
    pub fn push(&mut self, slot: u32) {
        self.slots.push(slot);
    }

    /// The slots of the path, from the module root.
    pub fn slots(&self) -> &[u32] {
        &self.slots
    }

    /// Whether the position is the module itself.
    pub fn is_root(&self) -> bool {
        self.slots.is_empty()
    }

    /// How many slots the path descends.
    pub fn depth(&self) -> usize {
        self.slots.len()
    }
}

impl fmt::Display for ItemSyntaxLoc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for slot in &self.slots {
            if !first {
                f.write_str(".")?;
            }
            first = false;
            write!(f, "{slot}")?;
        }
        Ok(())
    }
}

/// One entity of a module: its name, where it is in the syntax, and its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    loc: ItemLoc,
    /// Where the entity is written, or `None` for an entity the module did not write.
    ///
    /// The entities a module writes are found in its syntax; a prelude import is declared by
    /// lowering rather than by the module, and the module has no place to point at for it.
    syntax: Option<ItemSyntaxLoc>,
    data: EntityData,
}

impl Entity {
    /// The name of the entity.
    pub fn loc(&self) -> &ItemLoc {
        &self.loc
    }

    /// Where the entity is in the module's syntax, if the module wrote it.
    pub fn syntax(&self) -> Option<&ItemSyntaxLoc> {
        self.syntax.as_ref()
    }

    /// The data of the entity.
    pub fn data(&self) -> &EntityData {
        &self.data
    }

    /// The kind of the entity.
    pub fn kind(&self) -> ItemKind {
        self.data.kind()
    }

    /// Resolves the anchors the paths of this entity's data left unresolved.
    pub(crate) fn resolve(&mut self, module: ModuleId, scope: &LocalScope) {
        self.data.resolve(module, &self.loc, scope);
    }
}

/// The surface of one module: what the text of that module alone determines.
///
/// The tree holds the entities of the module with the data behind them,
/// the name of every entity, and where each entity is in the syntax.
/// It holds no body, and nothing that an edit inside a body can shift,
/// so an edit inside a body leaves the tree equal
/// and no reader of an existing entity of the module is invalidated.
///
/// Its value includes where the entities are in the syntax, because a position
/// is only meaningful together with the tree it was computed from;
/// the names and the scope are functions of the entities and are compared with them.
#[derive(Debug, PartialEq, Eq)]
pub struct ItemTree {
    module: ModuleId,
    /// The path the module is called by in its project: what its preamble declares,
    /// or the place of its file when it declares none.
    path: PlainPathId,
    /// What the module says about itself as a whole, which its preamble writes.
    attributes: ModuleAttributes,
    /// The entities, in the order the module declares them.
    entities: Arena<Entity>,
    /// What each name denotes in this revision: a function of `entities`.
    names: FxHashMap<ItemLoc, ModuleDefId>,
    /// What each name of the module denotes before another module is read.
    scope: LocalScope,
}

impl ItemTree {
    /// The module this tree describes.
    pub fn module(&self) -> ModuleId {
        self.module
    }

    /// What the module says about itself as a whole, which is what its preamble writes.
    ///
    /// A module without a preamble says nothing, and takes the prelude of its project.
    pub fn attributes(&self) -> ModuleAttributes {
        self.attributes
    }

    /// The path the module is called by in its project.
    ///
    /// Every module has one: what its preamble declares, or the place of its file
    /// when the module declares none. It is a claim about the file rather than an item of it:
    /// the module is named by its file ([`ModuleId`]), the path is what the project knows it by
    /// --- `project::main-module` --- and a module of no project is called by the name of its
    /// file. What checks that a declared path and the place of the file agree is the project.
    pub fn path(&self) -> PlainPathId {
        self.path.clone()
    }

    /// What each name of the module denotes before another module is read.
    pub fn scope(&self) -> &LocalScope {
        &self.scope
    }

    /// The entities of the module, in the order it declares them.
    pub fn entities(&self) -> impl Iterator<Item = (ItemLoc, ModuleDefId)> + '_ {
        self.entities
            .iter()
            .map(|(ix, entity)| (entity.loc.clone(), def_id(entity.data(), ix)))
    }

    /// The entity an id points at.
    ///
    /// # Panics
    ///
    /// Panics if the id was minted by another item tree.
    /// An id is a proof only inside the revision that holds it;
    /// a name is what crosses a revision.
    pub fn entity(&self, id: ModuleDefId) -> &Entity {
        &self.entities[id.ix()]
    }

    /// The data of the entity this name denotes, if this revision declares one.
    pub fn entity_data(&self, item: ItemLoc) -> Option<&EntityData> {
        self.id_of(item).map(|id| self.entity(id).data())
    }

    /// Whether a data type of the module declares a constructor under `name`.
    ///
    /// A constructor is not a name of the module's scope, and only the primary one is also
    /// a value name: a bare name that is no name of the module may still be a constructor, and
    /// the lowering reads this to tell the two apart ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub fn has_constructor(&self, name: &Name) -> bool {
        self.entities().any(|(_, id)| {
            match self.entity(id).data() {
                EntityData::Adt(data) => {
                    data.constructors
                        .iter()
                        .any(|constructor| &constructor.name == name)
                },
                _ => false,
            }
        })
    }

    /// The id of the entity this name denotes, if this revision declares one.
    pub fn id_of(&self, item: ItemLoc) -> Option<ModuleDefId> {
        self.names.get(&item).copied()
    }

    /// The name of an entity, by its id.
    ///
    /// # Panics
    ///
    /// Panics if the id was minted by another item tree.
    pub fn loc_of(&self, id: ModuleDefId) -> ItemLoc {
        self.entity(id).loc().clone()
    }

    /// Where the entity this name denotes is in the module's syntax.
    ///
    /// `None` for an entity that is not in this revision, and for one the module did not
    /// write, such as a prelude import: an entity without a place is an entity a host has
    /// nothing to mark.
    pub fn syntax_loc(&self, item: ItemLoc) -> Option<&ItemSyntaxLoc> {
        self.id_of(item).and_then(|id| self.entity(id).syntax())
    }

    /// The id of the entity that carries this name, narrowed to the kind of the name.
    pub fn id_of_kind<E: ModuleEntity>(&self, item: E::Loc) -> Option<E> {
        E::try_from(self.id_of(item.into())?).ok()
    }

    /// The id of the entity that owns a body, if this revision declares one under that name.
    pub fn body_id(&self, item: BodyLoc) -> Option<ModuleDefWithBodyId> {
        match item {
            BodyLoc::Function(loc) => {
                self.id_of_kind::<ModuleFunctionId>(loc)
                    .map(ModuleDefWithBodyId::Function)
            },
            BodyLoc::Const(loc) => {
                self.id_of_kind::<ModuleConstId>(loc)
                    .map(ModuleDefWithBodyId::Const)
            },
            // A member is not a module entity: it has no id of its own in the tree.
            BodyLoc::Member(_) => None,
        }
    }

    /// The name of an entity that owns a body, by its id.
    pub fn body_loc(&self, id: ModuleDefWithBodyId) -> BodyLoc {
        match id {
            ModuleDefWithBodyId::Function(id) => BodyLoc::Function(id.loc(self)),
            ModuleDefWithBodyId::Const(id) => BodyLoc::Const(id.loc(self)),
        }
    }
}

/// The id of a module-level entity of one kind.
///
/// An id is a proof of existence inside the item tree that minted it, and nothing outside it;
/// the kind rides in the type, so a pass that knows the kind it works with
/// gets the data of that kind without a match.
pub trait ModuleEntity: Copy + Into<ModuleDefId> + TryFrom<ModuleDefId> {
    /// The data the entity carries.
    type Data;

    /// The name of an entity of this kind inside its module.
    type Loc: ItemLocLike + Into<ItemLoc>;

    /// The kind this id belongs to.
    const KIND: ItemKind;

    /// The name the entity has in `tree`.
    ///
    /// # Panics
    ///
    /// Panics if the id was minted by another item tree.
    fn loc(self, tree: &ItemTree) -> Self::Loc;

    /// The data of the entity in `tree`.
    ///
    /// # Panics
    ///
    /// Panics if the id was minted by another item tree.
    fn data(self, tree: &ItemTree) -> &Self::Data;
}

/// What declaring an entity of a module produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// The name of the entity, which is what it is addressed by.
    pub loc: EntityLoc,
    /// Whether the module declared the name in a namespace this entity is declared in.
    ///
    /// The scope keeps the first declaration and the item tree keeps both entities, so that a
    /// name the module wrote twice is still nameable; what the duplicate means is a diagnostic
    /// the caller reports. An entity whose name is not there is no duplicate of anything, and
    /// neither is an entity with no name of its own.
    pub duplicate: bool,
}

/// Builds the item tree of one module.
///
/// The builder is the only thing that mints names: it owns the counter that disambiguates
/// entities declared under one name, and it is what resolves the anchors a caller left
/// unresolved, against the names the module declared and the projects it may name.
///
/// The order of the declarations is the order of the module's items:
/// it is the order the entities are numbered in, iterated in,
/// and the order an anonymous entity is named by.
#[derive(Debug)]
pub struct ItemTreeBuilder {
    module: ModuleId,
    path: PlainPathId,
    attributes: ModuleAttributes,
    entities: Arena<Entity>,
    names: FxHashMap<ItemLoc, ModuleDefId>,
    scope: LocalScope,
    /// How many entities of each kind and name have been declared.
    declared: FxHashMap<(ItemKind, Option<Name>), u32>,
}

impl ItemTreeBuilder {
    /// A builder for the item tree of `module`, called by `path` where its file stands.
    ///
    /// `path` is the place of the module's file, which is what the module is called by
    /// when its preamble declares no path of its own ([`ItemTreeBuilder::set_path`]).
    pub fn new(module: ModuleId, path: PlainPathId) -> Self {
        Self {
            module,
            path,
            attributes: ModuleAttributes::default(),
            entities: Arena::new(),
            names: FxHashMap::default(),
            scope: LocalScope::default(),
            declared: FxHashMap::default(),
        }
    }

    /// Records the path the module declares itself as, which is what its preamble writes.
    ///
    /// A module declares one path: a caller that records one replaces the place of the file
    /// the builder was given, and a caller that records a second one replaces the first.
    pub fn set_path(&mut self, path: PlainPathId) {
        self.path = path;
    }

    /// Records what the module says about itself as a whole, which its preamble writes.
    ///
    /// A module says one thing about itself: a caller that records a second list of attributes
    /// replaces the first.
    pub fn set_attributes(&mut self, attributes: ModuleAttributes) {
        self.attributes = attributes;
    }

    /// Records the projects the module may name, which is what a name at the root of a path is
    /// read against when it is no name of the module ([ADR-0016]).
    ///
    /// A module calls the project it is written in by the keyword `project` and by nothing
    /// else, so what a caller records here are the projects a name at the root of a path names:
    /// a caller that records a second list replaces the first.
    ///
    /// [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
    pub fn set_projects(&mut self, projects: &[ProjectId]) {
        self.scope.set_projects(projects);
    }

    /// Declares one entity of the module, and returns what declaring it produced.
    ///
    /// `name` is `None` for an entity that has no name of its own, such as an `impl`;
    /// such an entity takes part in the order of the module and in nothing else.
    pub fn declare(
        &mut self,
        name: Option<Name>,
        data: EntityData,
        syntax: ItemSyntaxLoc,
    ) -> Declared {
        self.declare_entity(name, data, Some(syntax))
    }

    /// Declares one import the prelude brings into the module, and returns its name.
    ///
    /// The import is an entity like any other, and the one thing that tells it apart is that
    /// the module did not write it: it has no syntax to be found at. A caller declares the
    /// prelude after the items of the module, so that what the module wrote is what its names
    /// denote and a prelude import that finds a name taken is quietly not what it denotes.
    ///
    /// `None` for an import that brings in no name --- a path that names nothing --- since a
    /// name that is not there is not a name a module has.
    pub fn declare_prelude(&mut self, import: &PreludeImport) -> Option<EntityLoc> {
        if import.name().is_missing() {
            return None;
        }

        let data = EntityData::Use(UseData {
            path: import.path().clone(),
            alias: None,
            visibility: Visibility::Private,
        });
        let declared = self.declare_entity(Some(import.name().clone()), data, None);

        Some(declared.loc)
    }

    /// Declares one entity, with the syntax it is written at if the module wrote it.
    fn declare_entity(
        &mut self,
        name: Option<Name>,
        data: EntityData,
        syntax: Option<ItemSyntaxLoc>,
    ) -> Declared {
        let kind = data.kind();
        let disambiguator = {
            let counter = self.declared.entry((kind, name.clone())).or_default();
            let current = *counter;
            *counter += 1;
            current
        };
        let item = ItemLoc::new(kind, name.clone(), disambiguator);
        let ix = self.entities.alloc(Entity {
            loc: item.clone(),
            syntax,
            data,
        });
        let id = def_id(self.entities[ix].data(), ix);
        self.names.insert(item.clone(), id);

        // What a name denotes in this module is recorded as the module declares it: a target
        // of this module, or an entry of its import table, since a `use` is not a definition
        // of it.
        let duplicate = match name {
            Some(name) => {
                let target = match &item {
                    ItemLoc::Use(import) => LocalTarget::Use(import.clone()),
                    _ => {
                        LocalTarget::Item(EntityLoc {
                            module: self.module,
                            item: item.clone(),
                        })
                    },
                };

                // The scope keeps the first declaration of a name in a namespace, and the one
                // that was not recorded is what a diagnostic is about.
                !self.scope.declare(name, target)
            },
            // An entity with no name of its own is in no scope, and is no duplicate of one.
            None => false,
        };

        Declared {
            loc: EntityLoc {
                module: self.module,
                item,
            },
            duplicate,
        }
    }

    /// Finishes the tree, resolving the anchors that no caller resolved.
    pub fn finish(mut self) -> ItemTree {
        for entity in self.entities.values_mut() {
            entity.resolve(self.module, &self.scope);
        }

        ItemTree {
            module: self.module,
            path: self.path,
            attributes: self.attributes,
            entities: self.entities,
            names: self.names,
            scope: self.scope,
        }
    }
}

for_each_item_kind!(define_entity_accessors);

#[cfg(test)]
mod tests {
    use mlkc_vfs::FileId;

    use super::{
        AdtData, BodyLoc, EntityData, EntityLoc, FunctionData, ImplData, ItemKind, ItemLoc,
        ItemLocLike, ItemSyntaxLoc, ItemTree, ItemTreeBuilder, ModuleEntity, ModuleFunctionId,
        ModuleId, Name, PreludeImport, UseData,
    };
    use crate::{
        def_map::{LocalEntry, LocalTarget, Namespace},
        id::{FunctionLoc, UseLoc, WrongKind},
        item_data::{Attributes, ModuleAttributes, ParamData, Signature, Visibility},
        path::{PathAnchor, PathData, PathRoot, PlainPath, PlainPathId},
        type_ref::TypeRef,
    };

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    /// The path the test module is called by where a test says nothing else.
    fn main_path() -> PlainPathId {
        PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")]))
    }

    /// A builder for the tree of the test module, called by where its file stands.
    fn builder() -> ItemTreeBuilder {
        ItemTreeBuilder::new(module(), main_path())
    }

    fn syntax(slot: u32) -> ItemSyntaxLoc {
        ItemSyntaxLoc::root().child(slot)
    }

    fn item(name: &str, kind: ItemKind) -> ItemLoc {
        ItemLoc::new(kind, Some(Name::new(name)), 0)
    }

    /// The data of a function.
    ///
    /// The name is an argument for the reader: a name lives in the entity's loc,
    /// not in its data, and the builder mints it from what `declare` is given.
    fn function(_name: &str) -> EntityData {
        EntityData::Function(FunctionData {
            attributes: Attributes::default(),
            visibility: Visibility::Private,
            signature: Signature::default(),
            ..FunctionData::default()
        })
    }

    /// The data of a data type, named for the reader as [`function`] is.
    fn adt(_name: &str) -> EntityData {
        EntityData::Adt(AdtData {
            attributes: Attributes::default(),
            visibility: Visibility::Private,
            ..AdtData::default()
        })
    }

    fn import(path: &str) -> EntityData {
        EntityData::Use(UseData {
            path: PlainPathId::new(PlainPath::from_segments([Name::new(path)])),
            alias: None,
            visibility: Visibility::Private,
        })
    }

    fn anonymous_impl() -> EntityData {
        EntityData::Impl(ImplData::default())
    }

    fn tree(items: &[(&str, EntityData)]) -> ItemTree {
        let mut builder = builder();
        for (slot, (name, data)) in items.iter().enumerate() {
            builder.declare(Some(Name::new(name)), data.clone(), syntax(slot as u32));
        }
        builder.finish()
    }

    #[test]
    fn an_inserted_entity_leaves_the_name_of_another_alone() {
        let before = tree(&[("f", function("f")), ("g", function("g"))]);
        let after = tree(&[
            ("f", function("f")),
            ("h", function("h")),
            ("g", function("g")),
        ]);

        let name = item("g", ItemKind::Function);
        let data = before.entity_data(name.clone()).expect("g to be there");
        let before_id = before.id_of(name.clone()).expect("g to be there");
        let after_id = after.id_of(name).expect("g to be there");

        // The position moved, so a cache keyed by one would have lost `g`.
        assert_ne!(before.id_of(item("f", ItemKind::Function)), Some(before_id));
        assert_ne!(before_id, after_id);
        // The data did not, so a cache keyed by the name still holds what it read.
        assert_eq!(after.entity_data(item("g", ItemKind::Function)), Some(data));
    }

    #[test]
    fn a_tree_of_one_module_is_equal_to_itself() {
        let items = [("f", function("f")), ("T", adt("T")), ("g", function("g"))];

        // Two revisions that declare the same things have equal trees:
        // this is what lets the driver keep the value it already has.
        assert_eq!(tree(&items), tree(&items));
    }

    #[test]
    fn the_names_and_the_ids_are_a_bijection() {
        let tree = tree(&[("f", function("f")), ("T", adt("T")), ("g", function("g"))]);

        for (loc, id) in tree.entities() {
            assert_eq!(tree.id_of(loc.clone()), Some(id));
            assert_eq!(tree.loc_of(id), loc);
        }
    }

    #[test]
    fn a_badly_named_entity_has_no_id() {
        let tree = tree(&[("f", function("f"))]);

        assert_eq!(tree.id_of(item("g", ItemKind::Function)), None);
        // The kind is part of the name: a data type named `f` is a different entity.
        assert_eq!(tree.id_of(item("f", ItemKind::Adt)), None);
    }

    #[test]
    fn a_duplicated_name_is_disambiguated() {
        let tree = tree(&[("f", function("f")), ("f", function("f"))]);

        let first = ItemLoc::new(ItemKind::Function, Some(Name::new("f")), 0);
        let second = ItemLoc::new(ItemKind::Function, Some(Name::new("f")), 1);
        assert!(tree.id_of(first.clone()).is_some());
        assert!(tree.id_of(second.clone()).is_some());
        assert_ne!(tree.id_of(first.clone()), tree.id_of(second));
        // The scope keeps the first declaration of a name.
        assert_eq!(
            tree.scope().get(&Name::new("f")),
            Some(&LocalEntry {
                value: Some(LocalTarget::Item(EntityLoc {
                    module: module(),
                    item: first,
                })),
                ..LocalEntry::default()
            }),
        );
    }

    #[test]
    fn an_entity_with_no_name_of_its_own_is_in_no_scope() {
        let mut builder = builder();
        let declared = builder.declare(None, anonymous_impl(), syntax(0));
        let tree = builder.finish();

        assert!(declared.loc.item.name().is_none());
        assert_eq!(declared.loc.item.kind(), ItemKind::Impl);
        assert!(!declared.duplicate);
        assert_eq!(tree.scope().len(), 0);
        assert_eq!(
            tree.entity_data(declared.loc.item).map(EntityData::kind),
            Some(ItemKind::Impl)
        );
    }

    #[test]
    fn an_entity_whose_name_is_not_there_is_in_no_scope() {
        let mut builder = builder();
        let first = builder.declare(Some(Name::missing()), function("f"), syntax(0));
        let second = builder.declare(Some(Name::missing()), function("f"), syntax(1));
        let tree = builder.finish();

        // A name that is not there is not a name the module declares: nothing is recorded,
        // and two entities whose names are lost are not duplicates of one another.
        assert!(tree.scope().is_empty());
        assert!(!first.duplicate);
        assert!(!second.duplicate);
        // Both entities are still entities of the module, told apart by their names.
        assert_ne!(first.loc, second.loc);
        assert_eq!(first.loc.item.disambiguator(), 0);
        assert_eq!(second.loc.item.disambiguator(), 1);
    }

    #[test]
    fn a_data_type_and_a_function_may_share_a_name() {
        let mut builder = builder();
        let adt = builder.declare(Some(Name::new("Box")), adt("Box"), syntax(0));
        let function = builder.declare(Some(Name::new("Box")), function("Box"), syntax(1));
        let tree = builder.finish();

        // The two are names of the module in different namespaces, and neither is in the
        // way of the other.
        assert!(!adt.duplicate);
        assert!(!function.duplicate);
        assert_eq!(
            tree.scope().get(&Name::new("Box")).map(LocalEntry::is_none),
            Some(false)
        );
        assert_eq!(
            tree.scope().anchor(&Name::new("Box"), Namespace::Ty),
            PathAnchor::Item(adt.loc),
        );
        assert_eq!(
            tree.scope().anchor(&Name::new("Box"), Namespace::Value),
            PathAnchor::Item(function.loc),
        );
    }

    #[test]
    fn a_use_is_an_entry_of_the_scope() {
        let tree = tree(&[("project", import("project"))]);

        assert_eq!(
            tree.scope().get(&Name::new("project")),
            Some(&LocalEntry {
                import: Some(UseLoc::try_from(item("project", ItemKind::Use)).expect("a use")),
                ..LocalEntry::default()
            }),
        );
    }

    /// One import of a prelude, as a path brings it in.
    fn prelude_import(path: &[&str]) -> PreludeImport {
        PreludeImport::of(PlainPath::from_segments(
            path.iter().map(|segment| Name::new(segment)),
        ))
    }

    /// The data an import of `path` has, as the builder gives it to a prelude import.
    fn prelude_data(path: &[&str]) -> EntityData {
        EntityData::Use(UseData {
            path: PlainPathId::new(PlainPath::from_segments(
                path.iter().map(|segment| Name::new(segment)),
            )),
            alias: None,
            visibility: Visibility::Private,
        })
    }

    #[test]
    fn a_prelude_import_is_an_entity_the_module_did_not_write() {
        let mut builder = builder();
        builder.declare(Some(Name::new("f")), function("f"), syntax(0));
        let import = builder
            .declare_prelude(&prelude_import(&["std", "prelude", "Int"]))
            .expect("an import to have a name");
        let tree = builder.finish();

        // The name is a name of the module, and what it denotes is the import.
        assert_eq!(
            tree.scope().anchor(&Name::new("Int"), Namespace::Ty),
            PathAnchor::Use(UseLoc::try_from(import.item.clone()).expect("a use")),
        );
        // The import is an entity of the module, with the path it names.
        assert_eq!(
            tree.entity_data(import.item.clone()),
            Some(&prelude_data(&["std", "prelude", "Int"])),
        );
        // And it has no place in the module's syntax: the module did not write it.
        assert_eq!(tree.syntax_loc(import.item.clone()), None);

        // It is declared after the items of the module, which is what makes the items win.
        let names: Vec<_> = tree
            .entities()
            .map(|(loc, _)| loc.name().cloned())
            .collect();
        assert_eq!(names, [Some(Name::new("f")), Some(Name::new("Int"))]);
    }

    #[test]
    fn a_name_the_module_declares_is_what_it_denotes() {
        let mut builder = builder();
        let declaration = builder.declare(Some(Name::new("Int")), adt("Int"), syntax(0));
        builder.declare_prelude(&prelude_import(&["std", "prelude", "Int"]));
        let tree = builder.finish();

        // The declaration is what the name denotes where a type belongs, and the prelude is
        // not recorded in a namespace the module declares itself.
        assert_eq!(
            tree.scope().anchor(&Name::new("Int"), Namespace::Ty),
            PathAnchor::Item(declaration.loc),
        );
    }

    #[test]
    fn a_name_the_module_imports_itself_shadows_the_prelude() {
        let mut builder = builder();
        let written = builder.declare(Some(Name::new("Int")), import("Int"), syntax(0));
        builder.declare_prelude(&prelude_import(&["std", "prelude", "Int"]));
        let tree = builder.finish();

        assert_eq!(
            tree.scope().anchor(&Name::new("Int"), Namespace::Ty),
            PathAnchor::Use(UseLoc::try_from(written.loc.item).expect("a use")),
        );
    }

    #[test]
    fn a_prelude_import_that_brings_in_no_name_is_not_declared() {
        let mut builder = builder();
        // A path of one name is a root and nothing else: there is no name for the import to
        // bring in, and nothing is declared.
        let import = builder.declare_prelude(&prelude_import(&["Int"]));
        let tree = builder.finish();

        assert_eq!(import, None);
        assert!(tree.scope().is_empty());
        assert_eq!(tree.entities().count(), 0);
    }

    #[test]
    fn a_module_remembers_what_it_says_about_itself() {
        assert!(builder().finish().attributes().is_none());

        let mut builder = builder();
        let mut attributes = ModuleAttributes::default();
        attributes.insert(&Name::new("no-prelude"));
        builder.set_attributes(attributes);
        let tree = builder.finish();

        assert!(tree.attributes().no_prelude);
        assert!(!tree.attributes().is_none());
    }

    #[test]
    fn a_signature_resolves_a_local_anchor() {
        let mut builder = builder();
        builder.declare(Some(Name::new("T")), adt("T"), syntax(0));
        builder.declare(
            Some(Name::new("f")),
            EntityData::Function(FunctionData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                signature: Signature {
                    params: vec![ParamData {
                        ty: Some(TypeRef::Path(PathData::ident(
                            Name::new("T"),
                            PathAnchor::Unresolved,
                        ))),
                    }],
                    ret: None,
                },
                ..FunctionData::default()
            }),
            syntax(1),
        );
        let tree = builder.finish();

        let Some(EntityData::Function(data)) = tree.entity_data(item("f", ItemKind::Function))
        else {
            panic!("f is a function");
        };
        assert_eq!(
            data.signature.params[0].ty,
            Some(TypeRef::Path(PathData::ident(
                Name::new("T"),
                PathAnchor::Item(EntityLoc {
                    module: module(),
                    item: item("T", ItemKind::Adt),
                }),
            ))),
        );
    }

    #[test]
    fn a_name_of_another_module_stays_unresolved() {
        let mut builder = builder();
        builder.declare(
            Some(Name::new("f")),
            EntityData::Function(FunctionData {
                attributes: Attributes::default(),
                visibility: Visibility::Private,
                signature: Signature {
                    params: Vec::new(),
                    ret: Some(TypeRef::Path(PathData::ident(
                        Name::new("Other"),
                        PathAnchor::Unresolved,
                    ))),
                },
                ..FunctionData::default()
            }),
            syntax(0),
        );
        let tree = builder.finish();

        let Some(EntityData::Function(data)) = tree.entity_data(item("f", ItemKind::Function))
        else {
            panic!("f is a function");
        };
        assert_eq!(
            data.signature.ret,
            Some(TypeRef::Path(PathData::ident(
                Name::new("Other"),
                PathAnchor::Unresolved,
            ))),
        );
    }

    #[test]
    fn an_entity_remembers_where_it_is_in_the_syntax() {
        let tree = tree(&[("f", function("f"))]);

        assert_eq!(
            tree.syntax_loc(item("f", ItemKind::Function)),
            Some(&syntax(0)),
        );
    }

    #[test]
    fn a_body_has_a_name_only_if_its_kind_owns_one() {
        let tree = tree(&[("f", function("f")), ("T", adt("T"))]);
        let body =
            BodyLoc::try_from(item("f", ItemKind::Function)).expect("a function owns a body");

        let id = tree.body_id(body.clone()).expect("f to be there");
        assert_eq!(tree.body_loc(id), body);

        let error = BodyLoc::try_from(item("T", ItemKind::Adt)).unwrap_err();
        assert_eq!(error, WrongKind {
            expected: ItemKind::Function,
            found: ItemKind::Adt,
        },);
    }

    #[test]
    fn the_typed_accessors_agree_with_the_erased_ones() {
        let tree = tree(&[("f", function("f"))]);
        let loc = FunctionLoc::try_from(item("f", ItemKind::Function)).expect("a function");

        let id = tree
            .id_of_kind::<ModuleFunctionId>(loc.clone())
            .expect("f to be there");
        assert_eq!(id, loc.id_in(&tree).expect("f to be there"));
        assert_eq!(id.loc(&tree), loc);
        assert_eq!(
            loc.data_in(&tree),
            match tree.entity_data(item("f", ItemKind::Function)) {
                Some(EntityData::Function(data)) => Some(data),
                _ => panic!("f is a function"),
            }
        );
    }

    #[test]
    fn the_syntax_position_is_shown_as_a_path() {
        assert_eq!(syntax(3).to_string(), "3");
        assert_eq!(syntax(3).child(1).to_string(), "3.1");
        assert!(ItemSyntaxLoc::root().is_root());
        assert_eq!(syntax(3).child(1).depth(), 2);
    }
}
