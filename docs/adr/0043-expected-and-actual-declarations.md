# Conditional compilation by expected and actual declarations

- Status: proposed
- Date: 2026-12-03

## Context and Problem Statement

The standard library must offer one interface to a program and different implementations to
the platforms a program can run on.
A browser and a native process differ in what they can reach:
a browser has no file system,
and a process has no console of a page.
The library also needs a name that only one platform provides,
such as the one a browser API is reached by.

A platform mode inside the compiler is what the project rejects:
a parse that depends on a mode makes an edit of a buffer depend on a setting that is not text,
and the driver's incrementality is a function of the inputs a host pushed ([ADR-0008](0008-compiler-driver.md)).
The mechanism has to keep a common module independent of the platform it is compiled for.

## Decision Drivers

- A common module is parsed, lowered, and checked once, and the result is the same on every
  platform.
- A platform is chosen by what a host records, not by a flag of a parse.
- A call of a common name resolves to the signature of the interface and to the body of the
  platform, and the stages after MIR see one call.
- A mistake of a platform implementation is reported where it is written.
- The driver keeps its shape: inputs are pushed and values are pulled, and a pass is a pure
  function of its input.

## Considered Options

- **A platform mode in the compiler** — a target string chooses what the parser, the checker, and
  the code generator read.
- **`#[cfg(...)]` on items** — a conditional attribute removes declarations before lowering.
- **Expected and actual declarations** — a common module declares a name with `#[expect]`, a
  platform module implements it with `#[actual]`, and a project pairs the two.
- **Platform modules selected by file name** — the loader picks one file for a module name.

## Decision Outcome

Chosen option: "Expected and actual declarations", with the platform chosen by the set of
modules a host records.

### `#[expect]` and `#[actual]`

An `#[expect]` function declares the signature of a name of its module and no body:

```mlk
#[expect]
pub fun platform-name(): String
```

An `#[actual]` function is the implementation of one expected declaration of its project:

```mlk
#[actual]
pub fun platform-name(): String = "browser"
```

The two are paired by name within a project.
An expected declaration is part of the interface of its module: a caller checks against it and
never learns which body a program selected.
An actual function is a public function of its module, so the module that provides it exports
it.
A pair whose signatures differ, an actual with no expected declaration, an expected declaration
with no actual, and a name that a project declares more than once are reported by the driver.

`#[expect]` and `#[actual]` are attributes of a function.
The other attributes — `#[builtin]`, `#[extern]`, `#[entry]` — do not combine with them,
and an expected declaration with a body or an actual function without one is a lowering error.

### A platform is a set of modules

The standard library has common modules and platform modules:

```
library/std/
    core.mlk                  common
    ops.mlk                   common
    containers.mlk            common
    string.mlk                common
    runtime.mlk               common, with the expected names
    prelude.mlk               common
    runtime/native.mlk        the `native` actuals
    runtime/browser.mlk       the `browser` actuals
    browser.mlk               a module of the browser library only
```

A host asks the driver for the library of a platform, and the driver records the common
modules and the modules of that platform.
The compiler has no platform setting: the project graph holds the modules a host recorded,
and the pairing reads them.

This is the improvement on the Kotlin model that the record takes:
there is no compilation mode and no source set hidden from a file,
so a buffer a person edits is parsed and checked exactly as it stands,
and a change of platform is a change of the modules a host pushed rather than a change of a
parse.

### A call is lowered to the actual function

The pairing is a value of the project.
The construction of MIR reads it and writes a call of an expected function as a call of the
function the project pairs with it.
What the stages after the lowering see is therefore an ordinary call:
the interpreter runs the actual body, codegen imports the actual function from the module that
declares it, and the link plan instantiates that module before its callers.

The common module's own MIR is a function of the selected actuals, not of the text of an
actual function.
Changing the body of an actual invalidates the module that declares it and the bodies that
inline it, and nothing else;
changing which actual is selected is a change of the driver's modules, and is what a host
does when it records another platform.

### Positive Consequences

- A common module has one meaning on every platform, and no parse reads a mode.
- A platform is ordinary project composition: a host pushes the modules it wants, as it pushes
  any other module.
- The compiler's later stages know nothing of platforms: they see calls of functions.
- The interface of a common module is the expected signature, so a platform's implementation
  cannot change what a caller checks.

### Negative Consequences

- Pairing is by name within a project, so two expected declarations of one name in one project
  are ambiguous and reported. A qualified pairing syntax can be added later.
- A generic expected or actual function is not paired yet; the driver reports it rather than
  comparing types whose parameters are owned by two entities.
- A driver holds one library: a host that wants two platforms compiled at once records two
  drivers, or the library gets a target-aware loader later.

## Links

- Inputs by push, and the driver's slots: [0008](0008-compiler-driver.md)
- The standard library and its project: [0015](0015-standard-library.md)
- The module graph a platform is a set of: [0016](0016-inter-module-resolution.md)
- MIR, which the call is lowered into: [0019](0019-mir.md)
- The pass contract: [0009](0009-pass-contract.md)
- Implementation: `mlkc-lower`, `mlkc-hir-ty`, `mlkc-mir-build`, `mlkc-driver`, `mlkc-stdlib`
