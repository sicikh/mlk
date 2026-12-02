//! What the tests of the crate share.
//!
//! A body is the body of an entity, and an entity's name is minted by an item tree
//! ([ADR-0010]); a test that needs an owner, or a class for a dictionary, builds a module of
//! them and takes the names from it.
//!
//! [adr-0010]: ../../docs/adr/0010-stable-entity-identity.md

use mlkc_hir_def::{
    BodyEntityLoc, BodyLoc, ClassData, ClassLoc, EntityData, EntityLoc, FunctionData, ItemLoc,
    ItemLocLike, ItemSyntaxLoc, ItemTree, ItemTreeBuilder, ModuleId, Name, PathRoot, PlainPath,
    PlainPathId,
};
use mlkc_vfs::FileId;

/// The owner of a body of a test: the function `main` of a module of one.
pub(crate) fn owner() -> BodyEntityLoc {
    functions().0
}

/// The owner of the function `main` and the class of a module of a test.
///
/// The class is what a dictionary names; the function is what calls through it.
pub(crate) fn module() -> (BodyEntityLoc, EntityLoc<ClassLoc>) {
    let class = tree()
        .entities()
        .find_map(|(item, _)| {
            match item {
                ItemLoc::Class(loc) => {
                    Some(EntityLoc {
                        module: ModuleId(FileId::from_raw(0)),
                        item: loc,
                    })
                },
                _ => None,
            }
        })
        .expect("the module to declare a class");

    (functions().0, class)
}

/// The owners of the two functions of a module of a test: `main` and its `helper`.
pub(crate) fn functions() -> (BodyEntityLoc, BodyEntityLoc) {
    let tree = tree();
    let mut main = None;
    let mut helper = None;

    for (item, _) in tree.entities() {
        let ItemLoc::Function(loc) = item else {
            continue;
        };
        let owner = BodyEntityLoc {
            module: tree.module(),
            item: BodyLoc::Function(loc.clone()),
        };

        match owner.item.name().map(|name| name.as_str()) {
            Some("main") => main = Some(owner),
            Some("helper") => helper = Some(owner),
            _ => {},
        }
    }

    (
        main.expect("the module of a test to declare `main`"),
        helper.expect("the module of a test to declare `helper`"),
    )
}

/// A module of a test: two functions and a class.
fn tree() -> ItemTree {
    let mut builder = ItemTreeBuilder::new(
        ModuleId(FileId::from_raw(0)),
        PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
    );

    for (at, name) in ["main", "helper"].iter().enumerate() {
        builder.declare(
            Some(Name::new(name)),
            EntityData::Function(FunctionData {
                attributes: Default::default(),
                visibility: Default::default(),
                ..FunctionData::default()
            }),
            ItemSyntaxLoc::root().child(at as u32),
        );
    }

    builder.declare(
        Some(Name::new("Eq")),
        EntityData::Class(ClassData::default()),
        ItemSyntaxLoc::root().child(2),
    );

    builder.finish()
}
