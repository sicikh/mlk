# Make the type language a canonical, self-contained System Fω value

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[ADR-0017](0017-resolved-types.md) fixes a resolved type as a self-contained value
with three variants: `Adt`, `Fn`, and `Param`.
The language now needs kinds, type lambdas, partial application, associated-type projections,
opaque result types, and type aliases.
[`typeclasses.md`](../design/typeclasses.md) §3 sketches those additions,
and [`adts.md`](../design/adts.md) §3 depends on them,
but neither document fixes the canonical representation that equality, inference,
interfaces, and code generation are built on.

Three questions are open in the sketch and cannot be answered by an implementation detail:

- what is the relation between `Ty::Fn` and the builtin arrow constructor `(->)`,
  and between `Ty::Adt` and `Ty::App`;
- which entity owns a `TypeVarId`, now that classes, impls, members, aliases,
  associated types, and local data all bind type variables;
- how a type alias and a local data type fit into a `Ty` that must stay self-contained
  and comparable across a revision.

The question this record answers:
what exactly is a resolved type, which forms are canonical,
and what may a stored type contain?

## Decision Drivers

- A resolved type is a value, not a handle:
  it owns what it names and compares structurally ([ADR-0017](0017-resolved-types.md)).
- Equality must be cheap and stable:
  two types written differently and resolving to the same type must compare equal.
- A type may cross a module boundary and outlive the arena that produced it
  ([ADR-0010](0010-stable-entity-identity.md)).
- Incrementality:
  a normal form is a function of the type and of the tables it read,
  and it must not depend on interning order, allocation, or a global table
  ([ADR-0004](0004-module-system.md), [ADR-0008](0008-compiler-driver.md),
  [ADR-0009](0009-pass-contract.md)).
- Kinds are lexical and ground:
  no kind inference, no kind variables, and no unification of kinds
  ([`typeclasses.md`](../design/typeclasses.md) §3.1).
- The language is System Fω:
  types abstract over types and over type constructors,
  and application is curried in the core.
- The surface must stay writable:
  a partial application is a trailing-slot form, not an implicit lambda,
  and the builtin `Reader` alias names the partial arrow.
- No inference variable, substitution, level, or region may survive in a stored type:
  the checker is temporary ([ADR-0017](0017-resolved-types.md)).
- The representation must be additive:
  a later feature adds variants and rules, and does not replace the type
  ([ADR-0017](0017-resolved-types.md)).

## Considered Options

For the shape of a type:

- **A flat constructor application for data types and projections,
  an explicit spine for the other constructors** —
  `Ty::Adt` and `Ty::Project` hold their arguments flat,
  and `Ty::App` applies a type parameter, a lambda, or the builtin arrow.
- **One `App` spine for every application** —
  every type constructor is a leaf and every application is `App`.
- **Keep only `Adt`, `Fn`, and `Param`** —
  encode lambdas, projections, and partial application as an external table.

For the function type:

- **The arrow is a binary type constructor and `Ty::Fn` is its full application** —
  `Arrow : Type -> Type -> Type`,
  `Arrow[a, b]` normalizes to a one-parameter function,
  and a multi-parameter function is `Fn { params, ret }`.
- **`Ty::Fn` covers every function type and the arrow is only a constructor** —
  `Arrow[a, b]` normalizes to `Fn { params: [a], ret: b }`,
  and partial application is `App(Arrow, [a])`.
- **Make `Ty::Arrow` the function type itself** —
  a separate binary function type beside `Fn`; this duplicates the function type.

For aliases and local data:

- **Expand aliases at resolution** —
  `Ty` never holds an alias, and a local data type is an `AdtRef`.
- **Keep aliases and local names in `Ty`** —
  the type carries a source-level alias or a local entity that never crosses a boundary.

For a type-variable owner:

- **Keep `EntityLoc`** —
  the owner is always a module-level entity.
- **An owner enum** —
  a module entity or a local entity of a body.

## Decision Outcome

Chosen option:
a flat application for data types and projections,
an explicit spine for the other constructors,
aliases expanded at resolution,
an `AdtRef` that covers module and local data,
and an owner enum for `TypeVarId`.
The arrow remains a binary builtin constructor,
and `Ty::Fn` is the canonical fully applied function type.

The representation is:

```rust
/// A type, resolved and canonical.
pub enum Ty {
    /// A mistake already reported. It absorbs what it meets.
    Error,

    /// A data type constructor applied to a prefix of its arguments.
    ///
    /// `args.len() <= arity`; a shorter list is a partial application.
    Adt {
        adt: AdtRef,
        args: Vec<Ty>,
    },

    /// A parameter of the entity that owns the type.
    Param(TypeVarId),

    /// A fully applied function type.
    ///
    /// `Fn { params: [a], ret: b }` is the canonical one-parameter function,
    /// and a multi-parameter function keeps all parameters in one `Vec`.
    Fn {
        params: Vec<Ty>,
        ret: Box<Ty>,
    },

    /// The builtin binary type constructor `(->)`, of kind `Type -> Type -> Type`.
    Arrow,

    /// A type-level lambda, with a de Bruijn binder.
    Lam {
        binder: BoundVar,
        kind: Kind,
        body: Box<Ty>,
    },

    /// An application of a parameter, a lambda, or the arrow.
    ///
    /// `fun` is never an `App`; the spine is flat and `args` is not empty.
    App {
        fun: Box<Ty>,
        args: Vec<Ty>,
    },

    /// A fully or partially applied associated-type projection.
    ///
    /// The class arguments come first, then the associated type's own arguments.
    Project {
        class: EntityLoc<ClassLoc>,
        assoc: EntityLoc<AssocLoc>,
        args: Vec<Ty>,
    },

    /// An opaque result type. Its bounds live in the interface.
    Opaque(EntityLoc<OpaqueLoc>),
}
```

The supporting values are:

```rust
pub enum AdtRef {
    Module(EntityLoc<AdtLoc>),
    Local(LocalAdtId),
}

pub enum Kind {
    Type,
    Arrow(Box<Kind>, Box<Kind>),
}

pub struct BoundVar(pub u32);

pub struct TypeVarId {
    pub owner: TypeVarOwner,
    pub index: u32,
}

pub enum TypeVarOwner {
    /// A module-level entity: a function, class, impl, or alias.
    Entity(EntityLoc),
    /// A class or impl member: a method, an associated type, or an impl member.
    Member(EntityLoc<MemberLoc>),
    /// A local entity of a body: a function, data type, or impl.
    Local(LocalDefId),
    /// A member of a local impl.
    LocalMember(LocalMemberId),
}
```

`MemberLoc`, `AliasLoc`, `LocalAdtId`, `LocalImplId`, `LocalMemberId`, and the local arms of
`LocalDefId` are defined by [ADR-0038](0038-identity-interfaces-incrementality.md).
`ClassLoc`, `AssocLoc`, and `OpaqueLoc` are defined there as well.

### Canonical forms

A stored `Ty` is canonical.
The rules are:

- **`Ty::Adt` is a flat prefix.**
  `Result[Int, _]` is `Adt { adt: Result, args: [Int] }`;
  `Result[Int, String]` is `Adt { adt: Result, args: [Int, String] }`.
  The name `Adt` does not imply that the application is complete:
  the kind says whether arrows remain.
- **`Ty::Project` is a flat prefix.**
  `Index::Output[List[String], Int]` is a `Project` with both class arguments;
  `Container::Mapped[c, _]` is a `Project` with the class argument and the first own argument.
  A projection is never wrapped in `App`.
- **`Ty::App` applies a parameter, a lambda, or the arrow.**
  `App` is flattened: `fun` is not an `App`, and `args` is not empty.
  Applying an `Adt` or a `Project` writes its own argument list instead.
- **`Ty::Arrow` is a constructor, not a function type.**
  `Arrow` has kind `Type -> Type -> Type`.
  `App(Arrow, [a])` is the partial arrow, the reader;
  `App(Arrow, [a, b])` normalizes to `Fn { params: [a], ret: b }`.
- **`Ty::Fn` is the canonical fully applied function type.**
  A one-parameter function is `Fn { params: [a], ret: b }`;
  a multi-parameter function keeps its parameters in one `Vec`.
  There is no implicit currying:
  `(a, b) -> c` is `Fn { params: [a, b], ret: c }`,
  while `a -> b -> c` is `Fn { params: [a], ret: Fn { params: [b], ret: c } }`.
- **A lambda is normalized by β and η.**
  `App(Lam, args)` substitutes.
  `fn[t] => F[t]` with `t` not free in `F` normalizes to `F`,
  when the body is a constructor spine of `Adt`, `Project`, `App`, or `Arrow`.
  Eta is applied before the arrow's full application is rewritten to `Fn`,
  which is what makes `fn[a] => r -> a` the partial arrow rather than a lambda around `Fn`.
- **An alias is expanded.**
  `Ty` holds no alias variant.
  Alias expansion happens when the type is resolved,
  so every consumer sees the same type.
- **A local data type is an `AdtRef::Local`.**
  It is nameable only inside its body and never crosses an interface
  ([ADR-0035](0035-data-declarations-and-patterns.md), [ADR-0038](0038-identity-interfaces-incrementality.md)).
- **An opaque type is its identity.**
  `Ty::Opaque` names the occurrence;
  its bounds and ascriptions live in the interface, not in the type
  ([ADR-0037](0037-goal-resolution-and-dictionaries.md)).
- **`Error` absorbs.**
  Normalization and matching treat `Error` as already discharged,
  so one mistake is one diagnostic.
- **No inference state survives.**
  There is no inference variable, substitution, level, or region in `Ty`.
  The checker may create them, but the stored type has none.

### Kinds of the variants

- `Adt` has the data type's kind with `args.len()` arrows consumed.
  More arguments than the data's arity is an error.
- `Project` has the projection's kind with `args.len()` arrows consumed;
  its arity is the class's arity plus the associated type's own arity,
  and more arguments than that arity is an error.
- `Param` has the kind its owner records for the variable.
- `Fn` has kind `Type`.
- `Arrow` has kind `Type -> Type -> Type`.
- `Lam` has the arrow from its binder kind to its body kind.
- `App` applies the kind of `fun` to the kinds of `args`;
  a non-arrow at any step is an error.
- `Opaque` has kind `Type`.
- `Error` is accepted at any expected kind and absorbs.

### The surface of the type language

- **Kinds are lexical and ground.**
  A kind is `Type` or `k -> k`, right-associative.
  A binder's kind is written `Name : Kind`, and an omitted kind is `Type`.
  There is no kind inference and no kind variable.
  Kind checking is bottom-up:
  applying a constructor of kind `k1 -> k2` to an argument of kind `k1` has kind `k2`,
  and anything else is an error at that node.
- **An application is flat.**
  `Name[t1, …, tn]` has exactly the declared arity of the constructor.
  The surface arity of a data type, an alias, or a type lambda is its number of binders;
  a type variable's arity is the number of arrows in its kind.
  A trailing `_` is an unsupplied slot:
  `Result[Int]` is an arity error,
  `Result[Int, _]` is a partial application,
  and `Pair[_, _]` is the constructor itself and warns as redundant.
  A hole before a supplied argument is an error and suggests a type lambda.
  A `_` outside an argument list is an error.
  A call's `[]` and an entry's `[]` are not applications;
  they instantiate a prefix of the callee's parameters, from the front.
- **A type lambda is explicit.**
  `fn[t : Kind] => T` is the only way to abstract a parameter that is not trailing.
  The binder kind defaults to `Type`.
- **A function type is n-ary or curried, and the spelling says which.**
  `(T1, …, Tn) -> R` is `Fn { params: [T1, …, Tn], ret: R }`.
  `a -> b` is the one-parameter form.
  `a -> b -> c` associates right and is the curried type
  `Fn { params: [a], ret: Fn { params: [b], ret: c } }`.
  There is no implicit currying between the two.
- **An alias is transparent and non-recursive.**
  `type Name[params] = Ty` is part of the interface.
  The parameters default to `Type`, and the alias's kind is the kind of its right side.
  A cycle in the alias graph is a static error.
- **The builtin `Reader` alias is ordinary.**
  `#[builtin] pub type Reader[r] = fn[a] => r -> a`.
  `Reader` normalizes to the `Arrow` constructor,
  `Reader[r]` normalizes to `App(Arrow, [r])`,
  and `Reader[r][a]` normalizes to `Fn { params: [r], ret: a }`.
  `Functor[Reader[r]]` is the reader functor,
  and `Profunctor[Reader]` uses the arrow as a binary constructor.
- **`(->)` is the builtin binary constructor.**
  `(->)[a]` is an arity error that suggests `Reader[a]`;
  `(->)[a, _]` is legal and denotes the reader;
  `(->)[a, b]` normalizes to `Fn { params: [a], ret: b }`.
- **`?` is the inference placeholder.**
  Its expected kind is the kind of the position it stands in;
  it is a use-site metavariable, not an unsupplied slot.
  It may stand only in a type written by a body:
  the `[]` list of a call, the `[]` list of an entry, and inside a type written there.
  It may not stand in a signature, a data declaration, a class, or an impl head.
  A prefix of an instantiation list may write `?` for a slot left open before a written one;
  a trailing `?` says what an omitted tail says and warns as redundant.
  No stored type contains `?`.
  The current `_` inference placeholder migrates to `?`;
  a `_` in a type annotation outside an argument list becomes an error.

### Normalization, termination, and confluence

Normalization is a pure function of the type and of the impl tables it read.
It applies, in order:

1. alias expansion;
2. β for `App(Lam, args)`;
3. η for a lambda over a constructor spine;
4. the arrow's full application to `Fn`;
5. associated-type equation reduction, where the equation is visible.

The first four steps terminate because the lambda calculus of Fω is strongly normalizing
on well-kinded terms, and kind checking guarantees well-kindedness.
Aliases are non-recursive.
Associated-type equations are terminating by the rule of
[ADR-0036](0036-classes-impls-associated-types.md),
and they are confluent when that record's uniqueness rule holds.
A stored type is the normal form of those steps.
`Ty::Error` is preserved, and it absorbs.

### What crosses a boundary

`Ty` owns its names and can be cloned, compared, serialized, and retained.
`EntityLoc` is stable across a revision ([ADR-0010](0010-stable-entity-identity.md)).
`AdtRef::Local`, `LocalDefId`, a member owner, and a local `TypeVarId` owner are meaningful only
inside the owner that declares them; a local one never enters an interface.
A canonical type may still contain a neutral projection or a neutral application
when no equation or lambda reduces it;
that is a type, and it compares structurally.

## Positive Consequences

- One canonical equality covers data types, functions, partial applications, projections,
  and opaque types.
- `Reader` and the arrow are one constructor with one partial-application form,
  and the one-parameter function type is `Fn`.
- Aliases stay source-level names and disappear from the resolved value,
  so a reader in another module never depends on an alias table.
- Local data has a representation that never needs a module entity.
- `TypeVarId` can name a parameter of a class, an impl, a member, an alias, or a local entity.
- No inference state can leak into a stored type or an interface.

## Negative Consequences

- `Ty::Adt` and `Ty::Project` may be partial applications,
  so a code path that assumes a `Ty` is a complete type must check its kind.
- `Ty::Fn` and `App(Arrow, …)` are two forms, and every producer must normalize them consistently.
- Aliases are not in `Ty`, so diagnostics and the IDE need a source map to print the alias name;
  the builtin `Reader` marker is the one exception that can print a compact form.
- Eta-normalization order is observable: a checker that rewrites the arrow too early
  would lose `Reader[r]`, so the order is part of the contract.
- The change is a migration:
  `TypeRef::Infer`'s `_` becomes `?`,
  and every construction site of `Ty`, every `Refinement`, and every fixture must follow.

## Links

- Extends [ADR-0017](0017-resolved-types.md).
  The self-contained invariant stays; the variants and owner types grow.
- Uses the identity model of [ADR-0010](0010-stable-entity-identity.md).
- Makes the kinds and arrows of [`typeclasses.md`](../design/typeclasses.md) §3 concrete.
- Supplies the field types of [`adts.md`](../design/adts.md) §3.4.
- The equation rules are [ADR-0036](0036-classes-impls-associated-types.md).
- The canonical project value is [ADR-0038](0038-identity-interfaces-incrementality.md).
- The representation of a type in a word is [ADR-0040](0040-representation-of-data-and-dictionaries.md).
- The first implementation touches [`mlkc-hir-ty`](../../crates/mlkc-hir-ty) and
  [`mlkc-typeck`](../../crates/mlkc-typeck).
