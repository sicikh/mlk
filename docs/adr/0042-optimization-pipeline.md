# Optimize MIR and the WASM LIR with named passes and levels [ADR-0042]

- Status: proposed
- Date: 2026-12-03

## Context and Problem Statement

[ADR-0019](0019-mir.md) planned an optimization stage of `mlkc-mir-opt`
and named its first passes, and [ADR-0022](0022-wasm-lir.md) gave the WASM LIR
a pass pipeline of its own.
[ADR-0005](0005-compiler-pipeline.md) named Thin-LTO ---
a sequential whole-program phase that makes inlining decisions
and computes call-graph-dependent attributes ---
as the placeholder for the cross-function optimizations.
The `Options` of the driver already carry an `OptLevel`,
but no optional pass exists, so every level assembles the same program.

The pipeline now needs the optimizations themselves,
and it needs them to be inspectable:
a host that shows one stage of a body
must be able to turn one pass on and leave the rest off,
so that the effect of that pass is the diff a person reads.
The passes must therefore be named, individually selectable,
and grouped into levels the way conventional compilers do it.

The question:
which passes exist, in which order do they run,
how does a host select them,
and what does enabling or disabling one invalidate?

## Decision Drivers

- **The pass contract** ([ADR-0009](0009-pass-contract.md)):
  pure, total, deterministic, blind to everything but the input.
- **Incrementality** ([ADR-0004](0004-module-system.md),
  [ADR-0008](0008-compiler-driver.md)):
  a pass is keyed by what it reads,
  and changing one option must invalidate only what the option reads.
- **Inspectability** ([ADR-0006](0006-snapshot-testing.md)):
  every pass has a dump, and the editor must be able to show one pass alone.
- **Speed of the common case**:
  the editor compiles on every keystroke,
  so `O0` must run nothing optional,
  and the passes that do run must be cheap.
- **The language makes optimization easy**:
  every dictionary is a value built statically,
  overlapping impls are rejected, and `CheckedBody` records every discharged goal
  ([ADR-0037](0037-goal-resolution-and-dictionaries.md)),
  so devirtualization and specialization are local rewrites,
  not a second search.
- **The target is ours** ([ADR-0020](0020-wasm-backend.md), [ADR-0022](0022-wasm-lir.md)):
  no optimizer runs after us, so representation-level cleanup is ours or nobody's.

## Considered Options

- **One monolithic optimizer** --- a fixed sequence with a single on/off switch.
  Cheap to build, impossible to inspect.
- **Named passes with levels** --- a registry of passes, a preset per level,
  and per-pass overrides.
- **Passes configured by a host callback** --- the host decides order and inputs.
  Puts policy in every host and breaks determinism across hosts.

## Decision Outcome

Chosen option: "Named passes with levels",
because the pass registry is the smallest thing that makes the pipeline
both fast by default and explainable pass by pass.

### The passes

The MIR passes are functions `Body -> Body` in `mlkc-mir-opt`,
run in this order over the SSA form of one body:

| Pass           | What it does                                                                                                                                                     |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `copy-prop`    | replaces a value defined as a copy or a constant by what it copies, wherever it is read                                                                          |
| `const-fold`   | evaluates a `Prim` over constants with the semantics of [ADR-0018](0018-values-as-words.md); a division by zero is left to trap                                  |
| `simplify-cfg` | removes blocks nothing reaches, threads a `Goto` chain, merges a block into its single successor, and picks the target of a branch whose condition is a constant |
| `devirtualize` | replaces a call through a known dictionary by a call of the function value the dictionary field holds                                                            |
| `dce`          | removes the definitions that are pure and read by nothing, and the block parameters nothing reads; a call is dropped only when its callee is known pure          |

The whole-module passes are the Thin-LTO phase of [ADR-0005](0005-compiler-pipeline.md),
run in this order over every body of one module:

| Pass           | What it does                                                                                                          |
| -------------- | --------------------------------------------------------------------------------------------------------------------- |
| `purity`       | computes which functions cannot be observed: no call to an unknown or impure function, no division that may trap      |
| `inline`       | replaces a direct call of a small function by the body of that function, specialized by the arguments the call passes |
| `reachability` | marks the functions a program can call: the functions the module exports, and everything they name                    |

The LIR passes are functions in `mlkc-codegen-wasm`,
run after selection and collapsing and before structuring:

| Pass               | What it does                                                                                        |
| ------------------ | --------------------------------------------------------------------------------------------------- |
| `lir-const-fold`   | evaluates the integer and boolean instructions of the target over constant operands                 |
| `lir-devirtualize` | calls a function the body's own closure names directly, instead of calling through the closure      |
| `lir-dce`          | removes the instructions that are pure and read by nothing, and the values nothing defines or reads |

The passes the backend needs to be correct do not belong to the registry
and run at every level:
selection, `lir-collapse` (the box/open and cast rewrites of [ADR-0022](0022-wasm-lir.md)),
structuring, and local allocation.

### The levels

| Level | The passes it enables                                                                                             |
| ----- | ----------------------------------------------------------------------------------------------------------------- |
| `O0`  | none: the passes that the pipeline needs to be correct                                                            |
| `O1`  | `copy-prop`, `const-fold`, `simplify-cfg`, `devirtualize`, `dce`, `lir-const-fold`, `lir-devirtualize`, `lir-dce` |
| `O2`  | `O1` and the Thin-LTO phase: `purity`, `inline`, `reachability`                                                   |
| `O3`  | `O2` with a larger inlining budget                                                                                |

`O0` is the default: an editor that compiles on every keystroke pays for no optimization
it did not ask for.
The inlining budget is a property of the level:
`O3` inlines a function of up to four times the statements of `O2`.
A host that enables `inline` by an override at a lower level gets the `O2` budget.

### Selecting passes

The options of the driver ([`Options`](../../crates/mlkc-driver/src/driver/options.rs))
carry the level, a set of passes enabled in addition to it,
and a set of passes disabled from it.
The effective set is `preset(level) | enabled - disabled`;
the driver reads only the effective set, so a host that names every pass explicitly
and a host that names a level reach the same pipeline.

The set is a bitset over the named passes, so `Options` stays `Copy` and comparable,
and the options remain one versioned input of the driver ([ADR-0008](0008-compiler-driver.md)).
A change of either set is a new value of the options,
and only the slots keyed by what the changed pass reads are recomputed.

The host API takes the level and the overrides as data:
`setOptions` on the WASM boundary receives the debug format, the level,
and the comma-separated names of the passes to enable and to disable.
The editor shows a checkbox per pass;
toggling one sends the difference between the preset and the wanted set.

### The stages and their keys

The driver gains two stages and keys them like every other pass:

- `mir_opt`, a pass per body: the SSA form with the enabled per-body passes applied.
  Its slot is keyed by the SSA value and the effective MIR pass set.
- `thin_lto`, a pass per module: the purity of the module's functions,
  the bodies with the inlined calls, and the reachable set.
  Its slot is keyed by the SSA values of every body of the module and the effective Thin-LTO set.
- `lir`, still a pass per body, now reads the optimized MIR of the body:
  its slot is keyed by the value `mir_opt` produced, the module, and the effective LIR pass set.

`O0` reads the same values the pipeline reads today:
`mir_opt` and `thin_lto` hand the input back when their effective set is empty,
so their slots hold the SSA values themselves and nothing downstream is recomputed.
A body whose optimized form equals the input keeps the input's `Arc`,
which is what keeps the LIR slot of a body the driver already holds.

### Inlining and specialization

`inline` is the one optimization that needs a call graph, and
[ADR-0019](0019-mir.md) placed it in the whole-module phase for that reason.
This record fixes what it may inline:

- a direct call of a function of the same module whose body is in the module;
- the callee is not the caller and does not name the caller in its body,
  which keeps a cycle of functions from expanding;
- the callee is at most the level's budget of statements and blocks;
- the callee has no captures: a lambda is called through its closure, not directly.

The inlined body is the callee's SSA graph with fresh ids,
the arguments the call passes substituted for the parameters,
and every `Return` turned into the edge to one continuation block
that carries the call's result as a parameter.
The spans of the inlined statements and values are the callee's:
a debugger shows the line the code was written at, inlined or not.
The caller's own spans are untouched.

The pass runs to a fixpoint at each call site,
so inlining `f` into `g` exposes the calls `f` wrote to the same pass,
and a dictionary `f` passes to `h` becomes a known value in `g`.
That is what makes `devirtualize` a specialization:
after the call of a function that takes a dictionary is inlined,
the dictionary is a `Rvalue::Dictionary` of the caller,
and the call through it becomes a call of the function value the field holds.
The call is still a call through a closure in MIR;
the backend's `lir-devirtualize` turns it into a direct call
when the closure is the one the body built,
because the arguments of an indirect call already carry the closure
the machine ABI gives a function value.
The per-body passes run after the Thin-LTO phase for this reason.

### Thin-LTO analyses

`purity` and `reachability` are the call-graph-dependent attributes of
[ADR-0005](0005-compiler-pipeline.md).
`purity` is the greatest fixpoint of "cannot be observed":
a function is pure when none of its instructions can trap or print,
and every function it calls is pure.
A direct call of a function outside the module is impure,
and so is an indirect call or a call through a dictionary:
their target is not known to the analysis.

`reachability` starts from the functions the module exports,
follows the direct calls, the function values, and the closures the bodies write,
and marks what the program can call.
A function nothing reaches keeps its identity and its ABI
--- a function index of the module cannot move ---
but its body becomes one block that traps,
so the instructions it held are not encoded and the types it named are not planned.
This is the link-time dead code elimination Thin-LTO is for,
at the granularity of a function of a module.

### What the passes must keep

Two rules bind every pass of this record, as [ADR-0019](0019-mir.md) fixed them:

- **the SSA invariant survives it**: a pass validates its output in debug builds,
  and a body the pass cannot keep well-formed is a bug of the pass;
- **spans survive it**: a statement a pass rewrites keeps the span of the statement it replaced,
  and a statement it drops takes its span with it.

Determinism is the third:
the passes iterate arenas and ordered maps, never a `HashMap`'s order,
and an inlining decision depends on the module and the level and on nothing else.

### Positive Consequences

- A host can show one pass: enabling `const-fold` alone at `O0`
  makes the diff of the LIR or the WAT the effect of folding.
- `O0` is exactly the pipeline of today,
  so the editor's loop does not slow down because the optimizer now exists.
- Devirtualization and specialization fall out of a local rewrite plus inlining,
  because the language built every dictionary statically.
- The interpreter reads the same MIR,
  so an optimized body can be compared with the interpreter it is measured against.

### Negative Consequences

- Two stages and a crate more to key and test.
- A change to one body invalidates the Thin-LTO value of its module
  and the LIR of every body of the module at `O2` and above;
  that is the price of a call graph and exactly why `O0`/`O1` do not pay it.
- Inlining makes the LIR of a body depend on code of another body,
  so the LIR snapshot of a function shows statements another function wrote;
  the spans and the dump are what keep that reviewable.

### Deferred

- **Cross-module inlining.** It moves code between the WASM modules of the program,
  which is a change to translation units and to linking
  ([ADR-0021](0021-translation-units.md)), not a body rewrite.
- **Searched blankets.** An impl whose head leaves a parameter free
  would make purity and devirtualization read the impl tables;
  [ADR-0036](0036-classes-impls-associated-types.md) and
  [ADR-0037](0037-goal-resolution-and-dictionaries.md) defer them.
- **Coalescing locals and folding constants across blocks in the LIR.**
  The first version folds within a block and removes what nothing reads.
- **Profile-guided inlining and branch weights.** There is no profile yet.

## Links

- MIR and its planned passes: [0019-mir.md](0019-mir.md)
- The WASM LIR and its passes: [0022-wasm-lir.md](0022-wasm-lir.md)
- The stages and Thin-LTO: [0005-compiler-pipeline.md](0005-compiler-pipeline.md)
- The pass contract: [0009-pass-contract.md](0009-pass-contract.md)
- The driver and its keys: [0008-compiler-driver.md](0008-compiler-driver.md)
- The word model the folding follows: [0018-values-as-words.md](0018-values-as-words.md)
- Dictionaries and goals devirtualization reads: [0037-goal-resolution-and-dictionaries.md](0037-goal-resolution-and-dictionaries.md)
- Against Query Based Compilers, the Thin-LTO shape this record follows:
  <https://matklad.github.io/2026/02/25/against-query-based-compilers.html>
