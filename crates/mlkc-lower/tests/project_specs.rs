//! The spec tests of the lowering: the item tree and the bodies of every module of a project.
//!
//! Every project of the corpus has a test of its own, declared below, and a snapshot next to it
//! that holds what the lowering made of its modules ([ADR-0014]). The suite drives the shared
//! corpus through the driver, which is a dev-dependency of this crate, and a snapshot of this
//! file holds nothing but this stage: the parse, the resolution, the types, and the diagnostics
//! have suites in the crates that own them, and they compile the same corpus.
//!
//! The test names are the ones the review sees when a project changes, so they are spelled out
//! instead of derived from the names of the corpus. A new project needs a line here --- and in
//! the list of every suite of the pipeline --- and the suite fails when the corpus holds a
//! project that no test covers.
//!
//! `INSTA_UPDATE=always cargo test -p mlkc-lower` rewrites the snapshots, and the diff of them
//! is what a review reads ([ADR-0006]).
//!
//! [ADR-0006]: ../../docs/adr/0006-snapshot-testing.md
//! [ADR-0014]: ../../docs/adr/0014-syntactic-sugar.md

mod project_spec;

/// Declares a test per project, and the list of the projects they cover.
macro_rules! project_specs {
    ($($name:ident: $fixture:literal,)*) => {
        $(
            #[test]
            fn $name() {
                project_spec::run($fixture);
            }
        )*

        /// The projects the tests of this file cover.
        const FIXTURES: &[&str] = &[$($fixture,)*];
    };
}

project_specs! {
    // What a module takes from the rest of the project: the name of a module, the names under a
    // prefix of module paths, and a path rooted at the project.
    imports: "imports",

    // The names of the language, which the standard library declares: a project's prelude names
    // them, the module it names re-exports them, and the walk follows the re-export.
    prelude: "prelude",

    // A name a module re-exports is the path the module wrote: the walk continues in the module
    // that reads it, and the name it ends at is one of another module.
    reexports: "reexports",

    // What a module is told about when a path names nothing: the diagnostics of a resolution,
    // and the names they left unresolved.
    broken: "broken",

    // Two modules that name each other, one through a tree of imports: a cycle of names is
    // a diagnostic of every module of it, and the pipeline reads the project to the end.
    cycles: "cycles",

    // What the checker makes of every expression of a body: the literals, the operators over
    // `Int` and `Bool`, a call, and a `let`, each of them with the type it was checked to.
    expressions: "expressions",

    // The signatures the first check requires: missing types, an inferred `_`, and a public
    // function the lowering has already reported.
    missing_types: "missing-types",

    // What a check finds: a value where another one belongs, a callee that is not a function,
    // a call of the wrong arity, and a data type applied to arguments.
    type_errors: "type-errors",

    // The paths of a body, which a resolution never walks: a name a module keeps to itself, a
    // data type written where a value belongs, and a module that is not there.
    hidden_name: "hidden-name",

    // What the construction of MIR reports about a body the checker accepted: an integer
    // literal outside the 31-bit range of the word.
    out_of_range: "out-of-range",

    // A choice between expressions: the block that branches, the block of every arm, and the
    // block the arms meet in, in both forms of the MIR.
    branching: "branching",

    // What a lambda lowers to: the code lifted into the body's flat arena with its captures, the
    // closure the body creates over the slots they hold, and the `Capture` reads inside the code.
    lambdas: "lambdas",

    // What a function declared in a `local` lowers to: the signature the check gave it, the
    // direct call of it, and the function of the module its code is lifted into.
    locals: "locals",

    // What the names of the language lower to: a declaration, a parameter, and a reference of
    // each kind, with a prime and the letters of another alphabet written as they are.
    names: "names",

    // What a data type is worth: the constructors a body builds, the patterns it matches, and
    // the fields it reads, lowered into the MIR operations of [ADR-0040].
    //
    // [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    data: "data",
    data_modules: "data-modules",

    // What type arguments are worth: a data type applied to its arguments, a parameter of an
    // arrow kind applied to another constructor, and a field of that kind ([ADR-0034]).
    //
    // [adr-0034]: ../../docs/adr/0034-canonical-type-language.md
    generics: "generics",

    // What a type alias is worth: a name for a data type and for a function type, an alias with
    // parameters, an alias that names another alias, and an alias whose body is a type lambda
    // ([ADR-0041]).
    //
    // [adr-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    aliases: "aliases",

    // A class with a default method and an associated type, and an impl whose methods are
    // bodies of members ([ADR-0036]).
    //
    // [adr-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    classes: "classes",

    // A derived `Eq` of a nullary, a parameterized, and a recursive data type ([ADR-0039]).
    deriving: "deriving",

    // The checks of the class and impl tables: a superclass cycle, a context goal larger than
    // the head, a private type in a public impl, an unsealed private equation, and a misplaced
    // public impl ([ADR-0036]).
    //
    // [adr-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    class_checks: "class-checks",
}

/// A project of the corpus without a test is a snapshot nobody looks at.
#[test]
fn every_fixture_has_a_test() {
    let mut covered: Vec<String> = FIXTURES.iter().map(|it| (*it).to_owned()).collect();
    covered.sort();

    let fixtures = project_spec::fixtures();

    assert!(
        !fixtures.is_empty(),
        "no project was found in {}",
        mlkc_fixture::projects_dir().display(),
    );

    assert_eq!(
        fixtures, covered,
        "the projects of the corpus and the tests of this file disagree",
    );
}
