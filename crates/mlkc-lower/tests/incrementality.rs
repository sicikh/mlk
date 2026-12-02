//! What an edit does to the HIR of a module.
//!
//! The driver keeps the values it lowered and compares them with the ones a new revision
//! produces, so that it re-uses what an edit did not change ([ADR-0008]). That is worth
//! something only if an edit invalidates as little as it can: what is tested here is that
//! lowering holds up its end of it --- an edit inside one body leaves the item tree of the
//! module equal and every other body equal, and an entity added between two others leaves
//! their data equal.
//!
//! [ADR-0008]: ../../docs/adr/0008-compiler-driver.md

use mlkc_hir_def::{
    Body, BodyLoc, ItemLocLike, ItemTree, ModuleId, Name, Namespace, PathAnchor, Prelude,
};
use mlkc_lower::{LoweredModule, lower_body, lower_module};
use mlkc_parser_core::AnyParse;
use mlkc_syntax::ModuleRoot;
use mlkc_vfs::{FileId, RelPathBuf};

/// A function, another one, and nothing between them.
const TWO_FUNCTIONS: &str = "\
fun first(): Int = 1

fun second(): Int = 2
";

/// The same module with the body of one function edited.
const EDITED_BODY: &str = "\
fun first(): Int = 1 + 1

fun second(): Int = 2
";

/// The same module with an entity declared between the two.
const INSERTED_FUNCTION: &str = "\
fun first(): Int = 1

fun added(): Int = 0

fun second(): Int = 2
";

/// A module where a function is called, and no other kind of entity is named after it.
const CALLED: &str = "\
fun Box(): Int = 1

fun use_box(): Int = Box
";

/// The same module with a data type declared under the name the function has.
const CALLED_AND_NAMED_ELSEWHERE: &str = "\
data Box

fun Box(): Int = 1

fun use_box(): Int = Box
";

/// The path of the file the modules here are lowered from: the modules stand in no project,
/// and a module of none is called by the name of its file.
fn relative() -> RelPathBuf {
    RelPathBuf::try_from("main.mlk").expect("a relative path")
}

fn parse(source: &str) -> AnyParse {
    mlkc_parser::parse(source)
}

fn lower(source: &str) -> LoweredModule {
    let parsed = parse(source);
    let root = parsed.tree::<ModuleRoot>();

    // A prelude is not what this is about: the modules here are lowered without one, and the
    // types they write --- the `Int` of most of them --- are names nothing knows, which is an
    // error of the module rather than of what a test of an edit is about.
    lower_module(
        ModuleId(FileId::from_raw(0)),
        &root,
        &Prelude::none(),
        &[],
        relative().as_path(),
    )
}

/// The anchor of a name the module declares where a value belongs, which is what a dependent
/// of an entity records about it.
fn entity_anchor(tree: &ItemTree, name: &str) -> PathAnchor {
    let anchor = tree.scope().anchor(&Name::new(name), Namespace::Value);

    assert!(
        matches!(anchor, PathAnchor::Item(_)),
        "the module to declare an entity named `{name}`",
    );

    anchor
}

/// The body of the function `name`, lowered from the declaration it is written in.
fn body_of(lowered: &LoweredModule, name: &str) -> Body {
    let decl = lowered
        .bodies
        .iter()
        .find(|decl| {
            match decl.owner.item() {
                BodyLoc::Function(loc) => loc.name().is_some_and(|loc| loc == &Name::new(name)),
                BodyLoc::Const(_) | BodyLoc::Member(_) => false,
            }
        })
        .unwrap_or_else(|| panic!("the module to declare a body of `{name}`"));

    lower_body(&lowered.item_tree, &decl.decl, &[])
        .expect("a declaration of the work list to declare a body")
        .body
}

#[test]
fn a_body_edit_leaves_the_item_tree_equal() {
    let before = lower(TWO_FUNCTIONS);
    let after = lower(EDITED_BODY);

    // The surface of the module did not change, so nothing that read it has to be read again.
    assert_eq!(before.item_tree, after.item_tree);
}

#[test]
fn a_body_edit_leaves_the_other_bodies_equal() {
    let before = lower(TWO_FUNCTIONS);
    let after = lower(EDITED_BODY);

    // The body that was edited is a new value, and the one that was not is the value the
    // driver already holds.
    assert_ne!(body_of(&before, "first"), body_of(&after, "first"));
    assert_eq!(body_of(&before, "second"), body_of(&after, "second"));
}

#[test]
fn an_added_entity_leaves_the_data_of_its_neighbours_alone() {
    let before = lower(TWO_FUNCTIONS);
    let after = lower(INSERTED_FUNCTION);

    // What a dependent of an entity read is the data of it, and the entities around the one
    // that was added are the same ones: the first declaration of a name is still what that
    // name means. The positions the item tree records do change, since the module is longer,
    // and a position is not what a dependent keys on.
    for name in ["first", "second"] {
        let PathAnchor::Item(loc) = entity_anchor(&before.item_tree, name) else {
            panic!("`{name}` to be an entity of the module");
        };
        let data = before
            .item_tree
            .entity_data(loc.item.clone())
            .unwrap_or_else(|| panic!("the data of `{name}` to be in the tree"));

        assert_eq!(
            after.item_tree.entity_data(loc.item),
            Some(data),
            "the data of `{name}` is not the one it was",
        );
    }
}

#[test]
fn an_added_entity_leaves_the_bodies_of_its_neighbours_alone() {
    let before = lower(TWO_FUNCTIONS);
    let after = lower(INSERTED_FUNCTION);

    assert_eq!(body_of(&before, "first"), body_of(&after, "first"));
    assert_eq!(body_of(&before, "second"), body_of(&after, "second"));
}

#[test]
fn an_entity_added_in_another_namespace_leaves_a_body_alone() {
    let before = lower(CALLED);
    let after = lower(CALLED_AND_NAMED_ELSEWHERE);

    // A data type named like a function is not what a call of the function is anchored to, however
    // the module is ordered: what the name denotes where a value belongs did not change, so the
    // body that wrote it is the body the driver already holds. With one scope for all names it
    // would have been the data type, and every call of the function would have been re-lowered.
    assert_eq!(body_of(&before, "use_box"), body_of(&after, "use_box"));
}
