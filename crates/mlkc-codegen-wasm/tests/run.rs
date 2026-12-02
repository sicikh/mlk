//! Running a project: what the interpreter computes and what the modules compute agree.
//!
//! A run is a project of several modules with an entry point, written the way [`mlkc_fixture`]
//! writes one ([`harness::RUNS_DIR`]). Every run is compiled to WASM, interpreted in both forms
//! of MIR, and instantiated with `wasmtime`; the three have to print the same thing, and what
//! they print is the snapshot. The host functions are the ones the tests implement:
//! `print-int` and `print-bool` of `std::runtime` ([ADR-0015], [ADR-0021]).
//!
//! A run without a test is a snapshot nobody looks at, so a new one needs a line below.
//!
//! [adr-0015]: ../../../docs/adr/0015-standard-library.md
//! [adr-0021]: ../../../docs/adr/0021-translation-units.md

mod harness;

use std::{fs, path::PathBuf};

use harness::RunProject;
use mlkc_codegen_wasm::AbiType;
use mlkc_driver::{DebugInfo, OptLevel, Options};
use mlkc_interp::{Extern, Host, Trap, Value};
use wasmtime::{
    AnyRef, Caller, Config, Engine, FuncType, HeapType, I31, Instance, Linker, Module, RefType,
    Store, Val, ValType,
};

/// The directory the runs of a project live in, as the paths the tests name them by.
const RUNS_DIR: &str = harness::RUNS_DIR;

/// Declares a test per run, and the list of the runs they cover.
macro_rules! runs {
    ($($name:ident: $run:literal,)*) => {
        $(
            #[test]
            fn $name() {
                run($run);
            }
        )*

        /// The runs the tests of this file cover.
        const RUNS: &[&str] = &[$($run,)*];
    };
}

runs! {
    // Two modules of one project: `main` prints what a function of the other module computes,
    // and the interpreter, the two forms of MIR, and the instantiated modules all agree.
    two_modules: "two-modules",

    // Four modules linked in a chain: a call of a call, a boolean, and a choice are read back
    // the same way by the interpreter and by the modules.
    messages: "messages",

    // `main` prints what lambdas compute: one that captures, one that captures nothing, one
    // written in another, and one bound by a `let` and called at two types.
    lambdas: "lambdas",

    // `main` prints what functions declared in a `local` compute: a direct call, two that call
    // each other, a lambda written in one of them, and a lambda that calls one of them.
    locals: "locals",

    // Two modules of one project: a constructor built by the client, a closed type matched by
    // the client, an open type with a private alternative, and a type pattern.
    data: "data",

    // A data type applied to its arguments: a boxed value, a pair that is swapped, and a
    // higher-kinded parameter applied to a constructor, computed the same way by the
    // interpreter and by the modules ([ADR-0034]).
    //
    // [adr-0034]: ../../docs/adr/0034-canonical-type-language.md
    generics: "generics",

    // A class and its impl as dictionaries: a constrained function calls a member through its
    // binder, and a default method reads the required member through the dictionary the impl
    // built, so an override is what the call sees ([ADR-0037], [ADR-0040]).
    //
    // [adr-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    // [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    classes: "classes",

    // An impl with a context: its dictionary carries the context dictionary after the methods,
    // a member reads it from the dictionary it is called with, and a goal over a boxed value
    // discharges the element's dictionary through the impl's context ([ADR-0037], [ADR-0040]).
    //
    // [adr-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    // [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    contexts: "contexts",

    // Superclasses as dictionary fields: the impl of a subclass embeds the dictionary of the
    // superclass chosen where it is declared, a bound of the subclass calls a member of the
    // superclass through the projection, and a default of the superclass sees the override
    // ([ADR-0036], [ADR-0037], [ADR-0040]).
    //
    // [adr-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    // [adr-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    // [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    superclasses: "superclasses",

    // What a `deriving` clause generates: a structural `Eq` for a nullary data type, for a
    // data type with a parameter, and for a recursive data type ([ADR-0039]).
    //
    // [adr-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    deriving: "deriving",

    // Strings as GC arrays of bytes: equality, concatenation, the decimal text of an integer,
    // the quoted spelling, and a string pattern, computed the same way by the interpreter and
    // by the modules ([ADR-0018]).
    //
    // [adr-0018]: ../../docs/adr/0018-values-as-words.md
    strings: "strings",
}

/// The optimizer keeps the meaning of a program: the classes run, compiled at `O2`, prints
/// what the interpreter computes ([ADR-0042]).
///
/// [adr-0042]: ../../../docs/adr/0042-optimization-pipeline.md
#[test]
fn the_optimized_classes_run_prints_what_it_means() {
    run_at("classes", Options::new(DebugInfo::default(), OptLevel::O2));
}

/// An inlined call is not a call the module makes: at `O0` the helper the entry calls is the
/// WAT's `call $helper`, and at `O2` the call is the body of the helper ([ADR-0042]).
///
/// [adr-0042]: ../../../docs/adr/0042-optimization-pipeline.md
#[test]
fn an_inlined_call_is_not_a_call_of_the_module() {
    let source = "//- /main.mlk\n\
fun helper(x : Int) : Int = x + 1\n\
\n\
#[entry]\n\
pub fun main() : Unit =\n    print-int(helper(41))\n";

    let o0 = harness::run_project_with(source, Options::new(DebugInfo::None, OptLevel::O0));
    let o2 = harness::run_project_with(source, Options::new(DebugInfo::None, OptLevel::O2));
    let o0 = wat_of(&o0, "app::main");
    let o2 = wat_of(&o2, "app::main");

    assert!(
        o0.contains("call $helper"),
        "the unoptimized module to call its helper:\n{o0}",
    );
    assert!(
        !o2.contains("call $helper"),
        "the optimized module to have inlined the helper:\n{o2}",
    );
    assert!(
        o2.contains("call $print-int"),
        "the optimized module to call what the entry prints with:\n{o2}",
    );
}

/// The WAT of the module `name` of a run.
fn wat_of(project: &RunProject, name: &str) -> String {
    let at = project
        .names
        .iter()
        .position(|it| it == name)
        .unwrap_or_else(|| panic!("the run to hold `{name}`: {:?}", project.names));

    project.modules[at].wat()
}

/// Runs the run `name`, and checks it against its snapshot.
fn run(name: &str) {
    run_at(name, Options::default());
}

/// Runs the run `name` under `options`, and checks it against its snapshot.
fn run_at(name: &str, options: Options) {
    let project = harness::run_with(name, options);

    for module in &project.modules {
        module.validate();
    }

    assert!(
        project.plan.diagnostics.is_empty(),
        "the project to link without a report: {:?}",
        project.plan.diagnostics,
    );

    assert!(
        project.entry.is_some(),
        "the run to declare an entry point with `#[entry]`",
    );

    let cfg = interpret(&project, &project.cfg);
    let ssa = interpret(&project, &project.ssa);
    let wasm = instantiate(&project);

    assert_eq!(
        cfg.printed, ssa.printed,
        "the two forms of the project to agree",
    );
    assert_eq!(
        ssa.printed, wasm.printed,
        "the interpreter and the modules to agree",
    );

    let mut snapshot = String::new();

    snapshot.push_str("Modules, in the order they are linked:\n");

    for name in &project.names {
        snapshot.push_str(&format!("- `{name}`\n"));
    }

    if let Some((index, name, _)) = &project.entry {
        snapshot.push_str(&format!("\nEntry: `{}::{name}`\n", project.names[*index]));
    }

    snapshot.push_str("\nWhat the program printed:\n");

    for line in &ssa.printed {
        snapshot.push_str(&format!("- {line}\n"));
    }

    insta::with_settings!({
        prepend_module_to_snapshot => false,
        snapshot_path => RUNS_DIR,
    }, {
        insta::assert_snapshot!(name, snapshot);
    });
}

/// A run without a test is a snapshot nobody looks at.
#[test]
fn every_run_has_a_test() {
    let mut covered: Vec<PathBuf> = RUNS.iter().map(|run| harness::run_path(run)).collect();
    covered.sort();

    let runs = runs();

    assert!(!runs.is_empty(), "no run was found under {RUNS_DIR}");

    assert_eq!(
        runs, covered,
        "the runs under {RUNS_DIR} and the tests of this file disagree",
    );
}

/// The runs under [`RUNS_DIR`], as the paths the tests name them by.
fn runs() -> Vec<PathBuf> {
    let directory = harness::runs_dir();
    let entries = fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", directory.display()));

    let mut runs = Vec::new();

    for entry in entries {
        let path = entry.expect("the entry to be readable").path();

        if path.extension() == Some("mlk".as_ref()) {
            runs.push(path);
        }
    }

    runs.sort();

    runs
}

/// What a program printed, as a host records it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Output {
    printed: Vec<String>,
}

impl Host for Output {
    fn call(&mut self, function: &Extern, args: &[Value]) -> Result<Value, Trap> {
        let argument = args.first().and_then(Value::immediate);

        match function.name.as_str() {
            "print-int" => {
                let value = argument.expect("an immediate to print");

                self.printed.push(value.to_string());

                Ok(Value::Unit)
            },
            "print-bool" => {
                let value = argument.expect("an immediate to print");

                self.printed.push((value != 0).to_string());

                Ok(Value::Unit)
            },
            "print-string" => {
                let Some(Value::String(text)) = args.first() else {
                    panic!("a string to print");
                };

                self.printed.push(text.to_string());

                Ok(Value::Unit)
            },
            _ => {
                Err(Trap::host(format!(
                    "the test host does not implement `{function}`",
                )))
            },
        }
    }
}

/// Runs the entry point of the project in the interpreter.
fn interpret(project: &RunProject, program: &mlkc_interp::Program) -> Output {
    let mut output = Output::default();

    if let Some((_, _, entity)) = &project.entry {
        mlkc_interp::run(program, entity, &[], &mut output).expect("the program to run");
    }

    output
}

/// The store the host functions of a run record into.
#[derive(Debug, Default)]
struct HostData {
    printed: Vec<String>,
}

/// The WASM type a value crosses the ABI of a module as: an immediate is an `(ref i31)`, and a
/// word is an `eqref`.
fn abi_type(abi: AbiType) -> ValType {
    match abi {
        AbiType::Immediate => ValType::Ref(RefType::new(false, HeapType::I31)),
        AbiType::Word => ValType::Ref(RefType::EQREF),
    }
}

/// Instantiates every module of the project and runs the entry point.
fn instantiate(project: &RunProject) -> Output {
    let mut config = Config::new();
    config.wasm_gc(true);
    config.wasm_function_references(true);

    let engine = Engine::new(&config).expect("the engine to start");
    let mut store = Store::new(&engine, HostData::default());
    let mut linker: Linker<HostData> = Linker::new(&engine);

    // The host implements what the modules import and no module provides: the externs of the
    // project, by the canonical name the linker uses ([ADR-0021]).
    //
    // [ADR-0021]: ../../../docs/adr/0021-translation-units.md
    for ((module, name), shape) in &project.externs {
        let ty = FuncType::new(&engine, shape.params.iter().copied().map(abi_type), [
            abi_type(shape.ret),
        ]);
        let recorded = name.clone();

        linker
            .func_new(
                module,
                name,
                ty,
                move |mut caller: Caller<'_, HostData>, params, results| {
                    if recorded == "print-string" {
                        let Val::AnyRef(Some(value)) = &params[0] else {
                            panic!("a string to print");
                        };
                        let array = value
                            .as_array(&caller)?
                            .expect("a string to be an array of bytes");
                        let length = array.len(&caller)?;
                        let mut bytes = Vec::with_capacity(length as usize);

                        for index in 0..length {
                            let Val::I32(byte) = array.get(&mut caller, index)? else {
                                panic!("a byte of a string");
                            };

                            bytes.push(byte as u8);
                        }

                        caller
                            .data_mut()
                            .printed
                            .push(String::from_utf8(bytes).expect("a string to be UTF-8"));

                        results[0] = Val::AnyRef(Some(AnyRef::from_i31(
                            &mut caller,
                            I31::new_i32(0).expect("zero to be an immediate"),
                        )));

                        return Ok(());
                    }

                    let argument = match &params[0] {
                        Val::AnyRef(Some(value)) => {
                            value
                                .as_i31(&caller)?
                                .map(|value| value.get_i32())
                                .unwrap_or_default()
                        },
                        _ => 0,
                    };

                    caller.data_mut().printed.push(if recorded == "print-bool" {
                        (argument != 0).to_string()
                    } else {
                        argument.to_string()
                    });

                    results[0] = Val::AnyRef(Some(AnyRef::from_i31(
                        &mut caller,
                        I31::new_i32(0).expect("zero to be an immediate"),
                    )));

                    Ok(())
                },
            )
            .expect("the host function to be defined");
    }

    let mut instances: Vec<Instance> = Vec::new();

    for (index, compiled) in project.modules.iter().enumerate() {
        let module = Module::new(&engine, &compiled.wasm.bytes).expect("the module to compile");
        let instance = linker
            .instantiate(&mut store, &module)
            .unwrap_or_else(|error| panic!("`{}` to instantiate: {error}", project.names[index]));

        // The exports of a module are what the modules after it import: the linker resolves an
        // import by the canonical name of the provider ([ADR-0021]).
        for export in &compiled.wasm.exports {
            let function = instance
                .get_func(&mut store, &export.name)
                .unwrap_or_else(|| {
                    panic!("`{}::{}` to be exported", project.names[index], export.name)
                });

            linker
                .define(&store, &project.names[index], &export.name, function)
                .expect("the export to be defined");
        }

        instances.push(instance);
    }

    if let Some((index, name, _)) = &project.entry {
        let function = instances[*index]
            .get_func(&mut store, name)
            .unwrap_or_else(|| panic!("`{name}` to be exported"));
        let mut results = [Val::AnyRef(None)];

        function
            .call(&mut store, &[], &mut results)
            .expect("the entry point to run");
    }

    Output {
        printed: store.into_data().printed,
    }
}
