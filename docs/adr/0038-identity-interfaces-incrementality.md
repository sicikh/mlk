# Key data, class, and impl surfaces by stable identity and project-wide canonical types

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

The data, class, and impl design introduces entities that are not module-level functions:
constructors, fields, selectors, classes, associated types, impls, opaque types, and local data.
[ADR-0010](0010-stable-entity-identity.md) fixes identity as a name that survives a revision,
and [ADR-0016](0016-inter-module-resolution.md) fixes an interface as a function of one module's text.
[ADR-0017](0017-resolved-types.md) fixes a module's type surface as a value.

Two problems follow:

- an interface must name constructors, selectors, classes, impls, and associated types
  without reading another module's bodies;
- an associated-type projection may normalize through an impl in another module,
  while that impl's head may mention the data type whose field is being normalized.

A per-module surface that normalizes projections can therefore cycle:
module A's data field needs module B's impl table,
and module B's impl head needs module A's data interface.
A per-body normalization would make a type's normal form depend on the scope that reads it,
which breaks structural equality.

This record answers:
which entities have stable names,
what an interface holds,
where canonical types are computed,
which passes run project-wide,
and what invalidates what.

## Decision Drivers

- A name is the only identity that crosses a revision ([ADR-0010](0010-stable-entity-identity.md)).
- An interface is a function of the module's own text and never reads a body
  ([ADR-0016](0016-inter-module-resolution.md)).
- A resolved type is a self-contained value, and its canonical form is global
  ([ADR-0017](0017-resolved-types.md), [ADR-0034](0034-canonical-type-language.md)).
- The pull graph stays stratified:
  a project-wide pass may iterate internally, but the driver sees one pure value
  ([ADR-0008](0008-compiler-driver.md), [ADR-0009](0009-pass-contract.md)).
- Body edits must not invalidate the project;
  impl and type-surface edits may, because they are genuinely global.
- Adding another private constructor to an open type must not invalidate clients,
  and the representation must stay stable ([ADR-0040](0040-representation-of-data-and-dictionaries.md)).
- Coherence for associated-type classes is project-wide, because an overlap is a project error
  ([ADR-0036](0036-classes-impls-associated-types.md)).
- Candidate order and dictionary field order must be deterministic
  ([ADR-0009](0009-pass-contract.md)).

## Considered Options

For canonical types:

- **Normalize in each module's surface** —
  simple, but the surface may cycle through another module's impl table.
- **Store projections unreduced and normalize in each body** —
  no cycle, but the same type has different normal forms in different scopes.
- **A project-wide canonical-type pass** —
  surfaces store neutral projections, and one sequential pass computes the global normal form.
- **No canonical form** —
  compare written types syntactically; rejected because aliases and equations would leak.

For coherence:

- **Per-module check** —
  cannot see a public overlap in another module.
- **Project-wide pass over impl tables** —
  sees every public equation; paid when an impl table changes.
- **No coherence check** —
  rejected; associated-type equations would not be canonical.

For identity:

- **Reuse module item identity for every nested entity** —
  constructors and fields become module items, which pollutes the modules' namespaces.
- **Nested locators under the owner** —
  a constructor is `(data, name)`, a field is `(constructor, label or index)`,
  and a selector is `(data, label)`.
- **Structural identity** —
  constructors and fields compared by shape; rejected because renaming must be observable.

## Decision Outcome

Chosen options:
nested stable locators,
a neutral `ModuleTypes` surface,
a project-wide `CanonicalTypes` value,
and a project-wide coherence pass.
The pull graph gains no cycle:
the cycle is broken by separating written types from their canonical project-wide form.

### Identity

The module-level kinds gain `Class` and `Alias`.
`ItemKind::Class`, `ClassLoc`, and `ModuleClassId` are appended for a class,
and `ItemKind::Alias`, `AliasLoc`, and `ModuleAliasId` for an alias;
the order of the existing kinds does not change.
`Impl` already exists as a module-level kind and becomes a named entity in its own namespace.
An alias lives in the type namespace; a class has its own namespace; an impl has its own.

The nested locators are:

```text
ConstructorLoc = data + constructor name + disambiguator
FieldLoc       = header field: data + label
               | own field: constructor + label or positional index
SelectorLoc    = data + label
TypePatternLoc = data
MemberLoc      = class or impl + member name + disambiguator
AssocLoc       = class + associated type name + disambiguator
OpaqueLoc      = owner entity + occurrence index
```

- A constructor is stable across reordering and changes when renamed.
- A type pattern is a generated pattern entity with identity `(data, type)`;
  it exists only for a single private constructor of a cased type and is not a value or a constructor.
- A header field is a data-level entity identified by its label;
  its selector is the value projection of that same entity.
  A constructor's own field is stable across reordering of the other fields;
  a positional own field is identified by its index, a named own field by its label.
- A repeated total label's selector is a generated entity with identity `(data, label)`;
  it has no data-level field declaration.
- A class member and an impl member are `MemberLoc`s nested in their owner.
  A member's name is stable in that owner; a reordering does not change it.
- An associated type belongs to its class; a superclass projection names the superclass's
  `AssocLoc`, not a new entity.
- An opaque type is one occurrence in a signature:
  two `impl` results are two `OpaqueLoc`s.
- A local data type, its constructors, fields, selectors, and impls are local entities of one body:
  `LocalAdtId`, local `ConstructorLoc`, local `SelectorLoc`, and `LocalDefId`.
  `LocalDefId` gains `Data(LocalAdtId)` and `Impl(LocalImplId)` arms beside its function and
  constant arms.
  A member of a local impl is a `LocalMemberId` owned by that impl.
  A local data type has no type pattern: the block is its whole visibility,
  so a private constructor is redundant.
  They never enter an interface.

`TypeVarId` uses the owner enum of [ADR-0034](0034-canonical-type-language.md):
a module entity, a class or impl member, or a local entity of a body.
The owner is stable with the entity; the index is the position in the entity's declaration.
A local data type's parameters are owned by its `LocalDefId::Data`;
a local impl's by its `LocalDefId::Impl`;
a local impl member's by its `LocalMemberId`.

The module namespaces gain:

- `Class` for a class name;
- `Impl` for an impl name;
- constructors and selectors are not module items.
  A data type's nested value namespace holds them.
  `T::Ctor` and `T::label` resolve through the data type;
  `use T::Ctor` and `use T::label` bring the name into the module's value namespace.
  The primary constructor is the one constructor also in the module's value namespace.

A class's nested namespace holds its associated types, aliases, and methods.
An impl name is imported into the impl namespace, not into values or types.

### Interfaces

The [ADR-0016](0016-inter-module-resolution.md) `Interface` stays a function of the module's own text
and still holds names, visibility, and re-exports, not types.
It gains:

- the class, impl, and alias names, in their namespaces;
- the data type's public constructor, header field, and public total label names,
  its type pattern name when one exists, and its open flag;
- the opaque type's name and visibility.

The design's "interface of a data type, class, or impl" is the pair of this name interface and the
typed surface below.
The typed surface and the impl tables carry:

- the data field, constructor, selector, and type-pattern field types;
- the class's parameter kinds, superclass applications, associated types and kinds,
  default flags, `required` formula, and class aliases;
- the impl's parameters, context, head, searched/explicit flag,
  and its public associated-type equations;
- the opaque type's bounds and ascriptions.

No body is in either half.
A derived impl's generated body is not in the surface;
its head, context, and visibility are.

The data interface is the one of [ADR-0035](0035-data-declarations-and-patterns.md).
The class and impl interface is the one of [ADR-0036](0036-classes-impls-associated-types.md).
The interface of an opaque type contains `O`, its bounds, and its ascriptions,
and never the hidden type.

### Surfaces and canonical types

`ModuleTypes` remains the resolved surface of one module,
but it holds **neutral** types:
aliases are expanded, applications are canonical ([ADR-0034](0034-canonical-type-language.md)),
but an associated-type projection is not reduced through another module's impl.
It is built from the module's own signatures and the names it imports,
never from another module's types and never from a body.
An alias is the exception: a module that applies an imported alias reads the alias table
of the declaring module ([ADR-0041](0041-alias-expansion-in-the-surface.md)).
It holds every entity that has a type:
functions, constants, data fields, constructors, selectors, class members, impl members,
aliases, and opaque bounds, keyed by their stable locators.

A new project value, `CanonicalTypes`, holds the normal form of every such type.
It is computed by a project-wide pass:

```text
canonical_types(ModuleTypes of the project graph, impl tables) -> CanonicalTypes
```

The pass is pure, total, and deterministic.
It applies the normalization of [ADR-0034](0034-canonical-type-language.md)
and the equations of [ADR-0036](0036-classes-impls-associated-types.md),
and it may iterate to a fixpoint internally.
The driver sees one value, not a fixpoint in the pull graph.
On a coherent set of equations the result is confluent;
on an incoherent set the pass still produces a deterministic value,
but the coherence pass reports the error and no code is generated.

The `check` of a body reads `CanonicalTypes` and the impl tables of the closed sets it computes.
It does not read `ModuleTypes` of another module to normalize a projection.
A failed search records the tables it read, including the empty results.
`CheckDeps` of [ADR-0017](0017-resolved-types.md) therefore carries `CanonicalTypes` in place of
the per-module `ModuleTypes`, and the impl tables of the closed sets;
`CheckedBody` records the goal sources of
[ADR-0037](0037-goal-resolution-and-dictionaries.md).

### Project-wide passes and order

Two project-wide passes join the pipeline:

- `canonical_types` — computes `CanonicalTypes` from every `ModuleTypes` and every impl table;
- `coherence` — checks the strict uniqueness rule of
  [ADR-0036](0036-classes-impls-associated-types.md)
  over the public searched impl tables in the project graph,
  and checks public equation visibility and sealed heads.

The order is:

1. `interface` — per module, from text;
2. `resolution` and `signatures` — per module, from interfaces;
3. `canonical_types` — project-wide, from surfaces and impl tables;
4. `coherence` — project-wide, from canonical types and impl tables;
5. `check` — per body, from `CanonicalTypes`, impl tables, and the body;
6. `mir` and later stages.

`coherence` reads no body.
`canonical_types` reads no body.
Their inputs are values the driver retains and compares.

### Driver keys

- `interface`: the module's own text.
- `resolution`: the module's own text and the interfaces its paths read.
- `ModuleTypes`: the module's own text and the names it resolved.
- `canonical_types`: every `ModuleTypes` in the project graph and every impl table.
- `coherence`: every impl table in the project graph and the class/associated-type interfaces.
- `check`: the body's text, `CanonicalTypes`, and the impl tables of the closed sets the body read,
  including the tables where a search found nothing.
- `mir`: the checked body and `CanonicalTypes`.

A body edit invalidates the body only;
a class default body and an impl member body are body edits.
A signature, data, alias, class-surface, or impl-surface edit invalidates the module's surface,
then `canonical_types` and `coherence`, then the bodies whose keys include them.
An impl addition invalidates `canonical_types` and `coherence`,
and the bodies whose closed set contains the impl's module,
including the bodies that searched it and found nothing.

The failed-search dependency is the property of [ADR-0004](0004-module-system.md):
the dependency is on the tables that were read, not on the non-existence of an impl as an unkeyed
global fact.

### What invalidates what

| change                                                           | interface change             | who rechecks                                                                  |
| ---------------------------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------- |
| add or remove a public constructor                               | yes                          | the module and its clients                                                    |
| add a private constructor to a single-constructor type           | yes (type pattern/open flag) | the module and its clients                                                    |
| add the first private constructor to a multi-constructor type    | yes (the open flag)          | the module and its clients                                                    |
| add another private constructor to an open type                  | no                           | the module only                                                               |
| change a public constructor's field type or label                | yes                          | the module and its clients                                                    |
| change a single private constructor's fields with a type pattern | yes (type pattern fields)    | the module and its clients                                                    |
| change a private constructor's fields in an open type            | no                           | the module only                                                               |
| add or change a header field                                     | yes                          | the module and its clients                                                    |
| add or remove a repeated public total label                      | yes (the selector)           | the module and its clients                                                    |
| rename the data type                                             | yes (identity)               | the module and its clients                                                    |
| rename a public constructor                                      | yes (constructor identity)   | the module and its clients                                                    |
| rename a private constructor                                     | no                           | the module only                                                               |
| rename a type parameter                                          | names only                   | the module; checked bodies need not                                           |
| change a field type's normal form through an impl                | yes (canonical type)         | the module and its clients                                                    |
| change a derived impl's generated body                           | no                           | the module only                                                               |
| change a derived impl's head or context                          | yes                          | the module and its clients                                                    |
| change a class default body                                      | no                           | the class module only                                                         |
| change a class `required` formula                                | yes                          | the class module and its impls                                                |
| change an impl member body                                       | no                           | the impl module only                                                          |
| add an explicit impl                                             | no                           | the module only                                                               |
| add a searched impl                                              | yes (the table)              | bodies whose closed set contains the module, or whose canonical types changed |
| change a local data type                                         | no                           | the body only                                                                 |
| change a local derive                                            | no                           | the body only                                                                 |

The "clients" column is the modules whose interfaces or bodies mention the data type.
A module that imports only a constructor still depends on the type's interface through the import.
A match reads the data interface:
its public constructor table, its type pattern, and its open flag.
A failed match still depends on that interface.

Adding another private constructor to an already open type changes neither the interface nor the
representation of a public value:
the open representation of [ADR-0040](0040-representation-of-data-and-dictionaries.md)
is already tagged, and public tags and public field offsets do not move.
That is what makes the "module only" row true.

### Candidate and dictionary order

The order of candidates in a layer is sorted by module path and then by entity id.
The order of dictionary fields is superclasses first,
then methods in the class declaration order.
The order is part of the value, not of an iteration order,
so two processes see the same dictionary and the same diagnostic.

### What this record does not decide

The search algorithm is [ADR-0037](0037-goal-resolution-and-dictionaries.md).
The runtime layout is [ADR-0040](0040-representation-of-data-and-dictionaries.md).
The syntax of the declarations is
[ADR-0035](0035-data-declarations-and-patterns.md) and
[ADR-0036](0036-classes-impls-associated-types.md).

## Positive Consequences

- The interface remains a function of one module's text.
- The cycle of a data field normalizing through another module's impl is broken:
  the surface stores a neutral projection, and one project-wide pass computes the normal form.
- Body checks read one canonical value, so two bodies agree on a type's identity.
- A body edit never invalidates the project;
  only a surface or impl edit does.
- Coherence is checked once per project, not once per goal.
- Constructor and selector identity is stable across reordering and precise on rename.

## Negative Consequences

- A project-wide `canonical_types` pass is paid when a type or impl surface changes.
  It is not paid for a body edit.
- A project-wide coherence pass is paid when an impl table changes.
- `ModuleTypes` no longer stores the final normal form;
  a consumer must read `CanonicalTypes` to compare a projection to a concrete type.
- The interface grows with class, impl, constructor, selector, and associated-type entries.
- Local entities need their own locator family and never share the module entity path.

## Links

- Identity: [ADR-0010](0010-stable-entity-identity.md).
- Interfaces: [ADR-0016](0016-inter-module-resolution.md).
- Types: [ADR-0017](0017-resolved-types.md), [ADR-0034](0034-canonical-type-language.md).
- Data: [ADR-0035](0035-data-declarations-and-patterns.md).
- Classes and impls: [ADR-0036](0036-classes-impls-associated-types.md).
- Search and dictionaries: [ADR-0037](0037-goal-resolution-and-dictionaries.md).
- Representation: [ADR-0040](0040-representation-of-data-and-dictionaries.md).
- The design is [`typeclasses.md`](../design/typeclasses.md) §§5.3, 7.6 and
  [`adts.md`](../design/adts.md) §6.
- The first implementation touches [`mlkc-hir-def`](../../crates/mlkc-hir-def),
  [`mlkc-hir-ty`](../../crates/mlkc-hir-ty), and [`mlkc-driver`](../../crates/mlkc-driver).
