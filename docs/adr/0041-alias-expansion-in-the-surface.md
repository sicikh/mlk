# Expand type aliases from the surface of the declaring module

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[ADR-0034](0034-canonical-type-language.md) makes a type alias transparent and non-recursive:
a resolved type holds no alias variant,
and an alias is expanded when the type is resolved.
An alias is part of the interface of its module,
and a module may name an alias another module exports.

[ADR-0038](0038-identity-interfaces-incrementality.md) says that the surface of a module
is built from its own signatures and the names it imports,
never from another module's types,
so that a signature does not depend on a signature of another module.
That rule cannot hold for an alias:
the body of an alias is a type,
and a module that applies an imported alias has to know the body to expand it.

The question: where the body of an alias lives,
what a reader of another module reads to expand one,
and how a change to an alias invalidates the modules that name it.

## Decision Drivers

- An alias is transparent ([ADR-0034](0034-canonical-type-language.md)):
  a reader of a type that names one sees the type the alias stands for, not a reference.
- The import graph of a program is acyclic ([ADR-0033](0033-import-cycles.md)):
  a module is read after the modules its names reach,
  so a signature may read the signature of a module it imports without a cycle in the pull graph.
- Incrementality ([ADR-0004](0004-module-system.md), [ADR-0008](0008-compiler-driver.md)):
  an edit to an alias moves the aliases and signatures that name it,
  and an edit to a data type does not move an alias that does not name it.
- Determinism ([ADR-0009](0009-pass-contract.md)): the alias tables are ordered values,
  and an alias is expanded to the same type wherever it is read.

## Considered Options

- **Carry the alias body in the name interface** (`Interface`),
  as a written type with anchors into the declaring module.
  The interface is built from the module's own text, before the scopes of the module are known,
  and a body that names an imported type has no anchor that a reader of another module could follow
  without the resolution of the declaring module.
- **Leave the alias unexpanded in the surface and expand it in the canonical-types pass.**
  A `Ty` would then hold an alias reference, which [ADR-0034](0034-canonical-type-language.md) rules out,
  and a signature would no longer be canonical on its own.
- **Read the alias table of the declaring module's typed surface** --- the chosen option.
- **Forbid an imported alias.** That makes the standard library unable to export one,
  and `Reader` is the first alias the design names ([ADR-0034](0034-canonical-type-language.md)).

## Decision Outcome

Chosen option: "Read the alias table of the declaring module's typed surface".
This is the exception the alias justifies:
[a record 0038](0038-identity-interfaces-incrementality.md) sentence applies to the types
that are normalized against impl tables,
and an alias is expanded before any impl is read.

### The alias table

`ModuleTypes` gains the aliases of the module, keyed by `AliasLoc`.

```rust
pub struct AliasType {
    /// The parameters of the alias, as the type variables of the alias entity.
    pub parameters: Vec<Ty>,
    /// The kinds of the parameters, in the order they are declared.
    pub parameter_kinds: Vec<Kind>,
    /// The body, with the parameters as `Ty::Param`s of the alias.
    pub body: Ty,
    /// The kind of the constructor: the parameter kinds folded over the kind of the body.
    pub kind: Kind,
}
```

The alias is a type-level constructor: its expansion is a lambda over its parameters,
and `Ty::lam` normalizes it by η.
A bare alias is that lambda, so `Reader` normalizes to the arrow
and `Reader[r]` to the partial arrow ([ADR-0034](0034-canonical-type-language.md)).
The kind of the alias is its constructor kind:
the parameter kinds folded over the kind of the body, so `Reader` has kind `Type -> Type -> Type`
even though it declares one parameter.

The aliases are resolved in one pass over the module's own declarations,
in a dependency order:
an alias may name an alias of the same module, declared before or after it,
and the resolver expands it from the table as it goes.
A cycle of aliases in one module is a static error at every alias of the cycle.

A module that names an alias of another module reads that alias from the typed surface
of the declaring module, which the pass was given by the driver.
The alias is expanded with its arguments substituted for its parameters,
and no impl table is read:
the body of an alias never contains an associated-type projection that a reader could reduce
before the equation's visibility is known.

### Kinds and arity

The arguments of an alias application number the alias's declared arity exactly,
the way an application of a data type does ([ADR-0034](0034-canonical-type-language.md)).
The kind of an argument is the kind the alias declares for its parameter.
The kind of the application is the kind of the replaced body.
A partial application of an alias whose body has more arrows than parameters
is the body of that kind, not a lambda:
`Reader[r]` is the reader constructor, and `Reader[r][a]` is the function type.

### What invalidates what

The signature pass of a module records the alias tables it read,
so the driver's slot for the signatures of the module is keyed by them.
An edit to an alias moves:

- the aliases of the same module that name it, in declaration order;
- the signatures of the modules that name it, including through a re-export;
- the bodies checked against those signatures;
- nothing else: an alias body that does not name a data type does not move the data.

An edit to the body of an alias never moves an impl or a dictionary, because no impl reads an alias
after expansion: the alias is gone from every type a later stage sees.

## Positive Consequences

- An alias is expanded once, at resolution, and every later stage sees one canonical type.
- A module may export an alias, which the standard library needs for `Reader`.
- The dependency on the declaring module is a signature dependency,
  and the import graph is acyclic, so the driver's pull graph stays stratified.
- The alias table is a small ordered value and compares structurally.

## Negative Consequences

- The signature pass of a module now reads the surfaces of the modules it imports,
  the exception [ADR-0038](0038-identity-interfaces-incrementality.md) must name.
- A change to an alias invalidates the signatures of every module that names it,
  which is more than a change to a data type that only invalidates what reads the shape.
- Import cycles are a mistake of the source already ([ADR-0033](0033-import-cycles.md));
  without that record this decision would have a cycle to answer for.

## Links

- [ADR-0004](0004-module-system.md): modules and their granularity.
- [ADR-0008](0008-compiler-driver.md): the pull graph and its slots.
- [ADR-0033](0033-import-cycles.md): imports form no cycle.
- [ADR-0034](0034-canonical-type-language.md): aliases are transparent and expanded at resolution.
- [ADR-0038](0038-identity-interfaces-incrementality.md): the surfaces and their canonical types.
