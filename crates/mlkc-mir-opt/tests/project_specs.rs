//! The spec tests of the optimizations: the MIR a project is left with at each level
//! ([ADR-0042]).
//!
//! The suite compiles the fixtures that exercise the passes --- a dictionary call and a
//! class method, a branch over constants, and a function declared in a `local` --- at `O1` and
//! `O2`, and the snapshot holds the optimized MIR of every body. The diff between the two
//! snapshots of one fixture is what the Thin-LTO phase does to it.
//!
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

mod project_spec;

use mlkc_driver::OptLevel;

/// A class with a default method and an associated type: the dictionary the body built is read
/// without the array lookup, and a small method is inlined into its caller.
#[test]
fn classes_at_o1() {
    project_spec::run("classes", OptLevel::O1);
}

#[test]
fn classes_at_o2() {
    project_spec::run("classes", OptLevel::O2);
}

/// A choice between expressions: the constants the folding computed decide a branch, and the
/// blocks nothing reaches are not blocks of the body.
#[test]
fn branching_at_o1() {
    project_spec::run("branching", OptLevel::O1);
}

#[test]
fn branching_at_o2() {
    project_spec::run("branching", OptLevel::O2);
}

/// A function declared in a `local`: a direct call of a small function is the body of that
/// function.
#[test]
fn locals_at_o1() {
    project_spec::run("locals", OptLevel::O1);
}

#[test]
fn locals_at_o2() {
    project_spec::run("locals", OptLevel::O2);
}

/// A data value, a pattern, and a field read: a constructor of a nullary type is a value the
/// folding and the dead code elimination keep where they may ([ADR-0040]).
///
/// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
#[test]
fn data_at_o1() {
    project_spec::run("data", OptLevel::O1);
}

#[test]
fn data_at_o2() {
    project_spec::run("data", OptLevel::O2);
}

/// The fixtures the tests of this file cover.
#[expect(
    dead_code,
    reason = "the list is what a review reads, and no test of this suite reads it"
)]
const FIXTURES: &[&str] = &["classes", "branching", "locals", "data"];
