//! The WASM back end: MIR to the backend's LIR, and LIR to a module ([ADR-0020][adr-0020]).
//!
//! The back end is three stages:
//!
//! - [`lower_function`] compiles one SSA body into the LIR of the backend
//!   ([ADR-0022][adr-0022]), in parallel with every other body: selection, and the passes that
//!   follow it ([ADR-0005][adr-0005], [ADR-0009][adr-0009]);
//! - [`emit_function`] encodes one body of the LIR, making no decisions of its own;
//! - [`assemble_module`] assigns indices, lays out the code section, and writes the sections,
//!   deterministically, so that two compilations of one module agree byte for byte.
//!
//! A word carries no kind ([ADR-0018][adr-0018]), but the backend often knows one: a parameter
//! whose signature says `Int` is an immediate, and the result of `int-add` is one. What it
//! knows is a [`Refinement`], computed by a forward dataflow over the SSA body: a value known to
//! be an immediate gets a `(ref i31)` local, so arithmetic needs no cast, and a value that is
//! only a word gets an `eqref` one, so a cast is emitted where precision is needed. Selection
//! writes those decisions down as instructions of the target, and the passes collapse what the
//! types made wider than the machine needs.
//!
//! The module this crate builds uses Wasm GC: a structure is a GC struct type, and the types of
//! a module are named, never erased. The value model of [ADR-0018][adr-0018] is visible in the
//! module, and a value is a word unless the checker makes it narrower.
//!
//! # The ABI
//!
//! A function crosses the boundary as the shape of its signature ([`FnShape`]): a parameter or
//! a result of an immediate type --- `Int`, `Bool`, `Unit` --- is an `(ref i31)`, and every
//! other one is a word, an `eqref`. An immediate therefore needs no cast at the entry, and only
//! a value that is known to be a word is cast where something more precise is needed.
//!
//! # Debug information
//!
//! The debug information of a module ([`DebugInfo`]) is one format and not two
//! ([ADR-0025][adr-0025]): [`DebugInfo::SourceMap`] writes the map of a browser, with the text
//! of every file embedded in the module, and [`DebugInfo::DwarfLines`] and
//! [`DebugInfo::DwarfFull`] write the tables of DWARF, which `lldb` and `gdb` read. The files
//! are read from the [`Origin`]s of the bodies and from the [`Sources`] the host hands to the
//! assembler; the addresses are the code-section offsets of the WASM DWARF convention, and the
//! columns of the map are byte offsets in the module.
//!
//! # What is not emitted yet
//!
//! The emitter reports [`CodegenDiag::Unsupported`] for a construct it does not lower yet
//! rather than emitting something wrong; every instruction the LIR has is emitted today, and a
//! string constant is the array of its bytes ([ADR-0018]). A call to a function of another
//! module, and a call to one declared `#[extern]`, is an import ([`ModuleImport`]), and the
//! linker resolves it
//! ([ADR-0021][adr-0021]). The DIEs of variables, locals allocated by live range, and folding
//! constants in the LIR are the next milestones of [ADR-0020][adr-0020] and [ADR-0025][adr-0025].
//!
//! [adr-0005]: ../../docs/adr/0005-compiler-pipeline.md
//! [adr-0009]: ../../docs/adr/0009-pass-contract.md
//! [adr-0018]: ../../docs/adr/0018-values-as-words.md
//! [adr-0020]: ../../docs/adr/0020-wasm-backend.md
//! [adr-0021]: ../../docs/adr/0021-translation-units.md
//! [adr-0022]: ../../docs/adr/0022-wasm-lir.md
//! [adr-0025]: ../../docs/adr/0025-debug-information-formats.md

mod allocate;
mod collapse;
mod dce;
mod devirtualize;
mod dwarf;
mod emit;
mod fold;
mod lower;
mod module;
mod refine;
mod select;
mod sourcemap;
mod strings;
mod structure;

pub use crate::{
    dwarf::{SourceFile, Sources},
    emit::{CodegenDiag, FuncArtifact, FunctionCtx, Origin, ValueDebug, emit_function},
    lower::{Lowering, lower_function},
    module::{
        ClosurePlan, ClosureTypes, DataKey, DebugInfo, EmittedFunction, ExportDecl, FnShape,
        FnSignature, ImportDecl, LoweredFunction, LoweredFunctions, ModuleFunction, ModuleImport,
        ModuleLayout, ModuleMir, WasmModule, assemble_module, compile_module, layout,
    },
    refine::{AbiType, Refinement},
};
