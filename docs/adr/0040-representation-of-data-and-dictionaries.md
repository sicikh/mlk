# Represent data, dictionaries, and packages with stable tags and uniform words

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[ADR-0018](0018-values-as-words.md) fixes every value as one tagged word.
[ADR-0019](0019-mir.md) fixes MIR as a uniform CFG over words.
The data and class designs add values that do not exist yet:

- sums, products, and nullary constructors;
- total selectors and field reads;
- dictionaries and dictionary constructors;
- packages for opaque result types.

The design sketches a representation:
one-field types are erased, multi-constructor types are tagged,
dictionaries are heap records, and packages hold a word and dictionaries.
The sketch leaves three implementation-critical questions open:

- is erasure guaranteed for a public type with a single private constructor;
- how are tags assigned so that adding a private constructor to an open type does not miscompile a
  client;
- how does a public field read work for an open type whose private constructors have different fields.

The last question is answered by the data visibility rule:
an open type exposes only header fields as public total labels.
The first two are answered here.

## Decision Drivers

- Every value is one word, and there is no monomorphization
  ([ADR-0018](0018-values-as-words.md)).
- A closed one-constructor/one-field type should be a zero-cost wrapper.
- Adding another private constructor to an open type must not invalidate clients
  ([ADR-0035](0035-data-declarations-and-patterns.md), [ADR-0038](0038-identity-interfaces-incrementality.md)).
- Public constructor tags and public field offsets must therefore be stable under private additions.
- A match on an open type has a default arm;
  a match on a closed type is exhaustive.
- A single-constructor match needs no tag, and a single-field pattern is the identity.
- A dictionary is a value like any other; there is no runtime search.
- A package is one word, even when it carries several dictionaries.
- Determinism: no tag, offset, or field order may depend on a hash iteration.
- The WASM back end uses the GC heap, so an aggregate keeps a type the engine can trace
  ([ADR-0018](0018-values-as-words.md), [ADR-0020](0020-wasm-backend.md)).

## Considered Options

For erasure:

- **Erase every one-constructor/one-field type** —
  including a public type with a single private constructor and a type pattern.
- **Erase only a closed one-constructor/one-field type** —
  a single private constructor with a type pattern is closed, so it is erased;
  an open type is always tagged.
- **Erase nothing** —
  every data value is a heap object with a tag.

For tags:

- **Dense declaration order** —
  tag `i` for the `i`-th constructor of the source.
- **Public order plus private range** —
  public tags follow the public constructor order in the interface;
  private tags in an open type start after the public count and follow private declaration order.
- **Identity hash** —
  a tag derived from the constructor name; collisions need a resolution rule.

For field access:

- **Uniform slot per label** —
  every constructor of the type reserves a slot for every total label.
- **Direct header slot, selector for repeated labels** —
  a header field has a stable offset;
  a repeated total label uses a generated selector that switches on the tag.
- **Selector call for every label** —
  simple, but a header read loses its direct offset.

## Decision Outcome

Chosen options:

- erasure is guaranteed only for a **closed** one-constructor/one-field type;
- an open type is always tagged;
- public tags follow the public constructor order, and private tags in an open type follow the public
  count;
- a header field has a stable offset, and a repeated total label uses a selector;
- a dictionary is a heap record, and a package is a heap record of a word and dictionaries.

### The representation of a data value

| shape                                   | representation                                                        |
| --------------------------------------- | --------------------------------------------------------------------- |
| zero constructors                       | uninhabited; no value exists                                          |
| one constructor, zero fields, closed    | a singleton word; no tag and no allocation                            |
| one constructor, one field, closed      | the field's word; no tag and no allocation                            |
| one constructor, several fields, closed | an untagged heap object with the fields in declaration order          |
| several constructors, closed            | a tagged heap object, or a tagged immediate for a nullary constructor |
| any open type                           | a tagged heap object, or a tagged immediate for a nullary constructor |

A **closed** type is one whose constructors are all public,
or one with exactly one private constructor and a public type pattern.
It is closed at every use site.
An **open** type is a public type with at least one private constructor that is not covered by a
type pattern.
Inside its own module every constructor is visible,
but the type is still open for representation and its representation is tagged.
An open type is tagged even when it has one public constructor and one field:
that is the price of adding a private alternative without recompiling clients.

The one-field erasure is a language guarantee, not an optimizer choice,
for a closed type with exactly one constructor and exactly one field.
The type stays nominal:
`Wrapper` and `Int` are distinct, and there is no implicit coercion.
The guarantee is attached to the shape, not to a keyword.
There is no `newtype` keyword in v1.

A one-field open type is not erased.
Its representation is a tagged heap object with a stable public tag and stable public field offsets.
A one-field closed type whose only constructor is private has a public type pattern and is erased
when the type name is cased;
that is the `Email` case of [ADR-0035](0035-data-declarations-and-patterns.md).
A private alternative in a multi-constructor type is an abstraction tool, not a zero-cost wrapper.

### Tags and offsets

- **A public constructor's tag is its position among the public constructors
  in the data interface.**
  Reordering public constructors changes the interface and rechecks clients;
  renaming a constructor changes its identity and rechecks clients.
- **A private constructor in an open type has tag `public_count + its position among the private
constructors`.**
  Adding a private constructor after the existing private ones does not move a public tag.
  Inserting a private constructor before an existing private one may move that private tag;
  only the data's own module reads private tags, and it recompiles.
- A public client switches on public tags and uses a default arm for private tags.
  It never needs to know the private tag values.
- **A header field has a stable offset in every constructor's representation.**
  It is the first field of the full field list, and it is present in every constructor,
  public or private.
  A public header read is a direct field access, even on an open type.
- **A repeated total label is public only when every constructor is public, or the type has a
  single private constructor with a type pattern, and every field is visible.**
  That implies a closed type.
  Its field read is compiled as the generated selector:
  a switch on the tag that projects the corresponding field.
  The selector is total, and the optimizer may replace it with a direct slot when all constructors
  agree.
- A constructor's own field read inside its own module uses the constructor's layout.
- The exact offsets within a constructor are the back end's business,
  as long as the interface's public offsets and tags follow the rules above.

### Match compilation

- A closed data type compiles to a tag switch over all public constructors.
  A single private constructor with a type pattern needs no tag; the type pattern is the identity.
  The switch is exhaustive, so no default arm is needed.
- An open data type compiles to a switch over the public tags plus a default arm for private tags.
- A single-constructor type needs no tag; a single-field pattern is the identity.
- A nullary constructor is a tagged immediate or a singleton, as the shape says.
- An empty match lowers to an unreachable MIR term.
- Literal patterns on `Bool`, `Int`, `String`, and `Unit` use the rules of
  [ADR-0035](0035-data-declarations-and-patterns.md).
- There is no runtime type test beyond the constructor tag.
- No type argument and no dictionary is needed to match:
  a data type is uniform, and its fields are words.

### Dictionaries

- A class compiles to a heap record:
  its superclass dictionaries first, in declaration order,
  then its method function values, in class declaration order.
- An impl compiles to a dictionary value.
  An impl with a context compiles to a dictionary constructor:
  a function from the context's dictionaries to this dictionary.
- A constrained function takes one hidden dictionary parameter per binder,
  in the order the binders are written, then the `impl` arguments in parameter order.
- A defaulted member is the class's default function applied to the dictionary being built.
  The dictionary is a knot; a default that calls another member sees an override.
- A dictionary is one word.
- There is no runtime search and no monomorphization.
  A generic function is compiled once; dictionaries flow as values.
- A recursive dictionary is built as a knot.
  Recursion is allowed only through a member function;
  an unguarded dictionary constructor cycle is rejected
  ([ADR-0037](0037-goal-resolution-and-dictionaries.md)).

### Packages

- An opaque result type is represented by a package:
  a heap record holding the hidden word and one dictionary per bound,
  with superclasses riding inside their dictionaries.
- A package is one word.
- A method call on a package reads the dictionary from the package.
- Passing a package to a constrained function passes the required dictionary as the hidden argument.
- With several bounds, a superclass goal is matched by the named bound first and by the
  superclass projection second.
- The hidden type is never in the interface and has no layout role for a client.
  A monomorphizing compiler would need it; this one does not.
- Changing the hidden type is a body change:
  no client is invalidated for checking.
  An optimizer that joins bodies may still see it
  ([ADR-0005](0005-compiler-pipeline.md)).

### MIR, LIR, and code generation

MIR gains operations for:

- constructing a data value with a tag and fields;
- testing a tag and projecting a field;
- constructing a dictionary record and a dictionary constructor;
- constructing a package and reading a dictionary from it;
- the unreachable term of an empty match.

The exact operation names are an implementation detail of
[ADR-0019](0019-mir.md); the record is amended to include the categories.
The WASM back end uses GC structs for aggregates, GC arrays for strings,
and tagged immediates for nullary constructors where the engine provides them
([ADR-0018](0018-values-as-words.md), [ADR-0020](0020-wasm-backend.md),
[ADR-0022](0022-wasm-lir.md)).
MIR names tags and fields in its own vocabulary and does not expose a WASM type.

Local data has the same representation as module data.
A local type never enters an interface, so its layout is private to its body.

Debug information may still name a nominal type, including an erased wrapper.
Only the runtime word is the field's word; the source type is not erased.

### Incrementality

- Adding another private constructor to an already open type leaves public tags and public offsets
  unchanged; clients are not rechecked.
- Adding a private constructor to a type that has no private constructor,
  or to a single-constructor type, removes or changes the type pattern and changes the open flag;
  clients recheck, and the representation may change.
- Adding a public constructor changes the interface and rechecks clients.
- Changing a private constructor's fields in an open multi-constructor type changes only the data's
  module.
- Changing the fields of a single private constructor with a type pattern changes the interface and
  rechecks clients.
- Changing a public constructor's field type or label changes the interface and rechecks clients.
- Changing a derived body changes only the data's module;
  changing a derived head or context rechecks clients.

## Positive Consequences

- A closed one-field wrapper is zero-cost, and a closed singleton needs no allocation.
- An open type can gain private constructors without moving a public tag or a public header offset.
- A public header read is direct even for an open type.
- A repeated total label is total through a selector, and the selector can be optimized.
- Dictionaries and packages are one word, and no monomorphization is needed.
- A match is a tag switch, not a runtime type test.

## Negative Consequences

- An open one-field wrapper is not zero-cost.
- Erasure is a closed-shape guarantee, not a universal one-field guarantee.
- A repeated total label can cost a selector call until the optimizer inlines it.
- Adding a private constructor before an existing private one changes private tags;
  the data's module recompiles, but clients do not.
- MIR, LIR, and code generation grow new operations and layout rules.
- A public derive on an open type can expose private constructor behavior;
  `private` is the escape.

## Links

- One word per value: [ADR-0018](0018-values-as-words.md).
- MIR: [ADR-0019](0019-mir.md).
- WASM back end: [ADR-0020](0020-wasm-backend.md), [ADR-0022](0022-wasm-lir.md).
- Data and patterns: [ADR-0035](0035-data-declarations-and-patterns.md).
- Classes and impls: [ADR-0036](0036-classes-impls-associated-types.md).
- Search and dictionaries: [ADR-0037](0037-goal-resolution-and-dictionaries.md).
- Identity and incrementality: [ADR-0038](0038-identity-interfaces-incrementality.md).
- Deriving: [ADR-0039](0039-deriving-equality-ordering-and-show.md).
- The design is [`adts.md`](../design/adts.md) §§3.9, 4.6 and
  [`typeclasses.md`](../design/typeclasses.md) §10.
- The first implementation touches [`mlkc-mir`](../../crates/mlkc-mir),
  [`mlkc-mir-build`](../../crates/mlkc-mir-build), [`mlkc-lir-wasm`](../../crates/mlkc-lir-wasm),
  and [`mlkc-codegen-wasm`](../../crates/mlkc-codegen-wasm).
