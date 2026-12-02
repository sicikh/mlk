# Declare classes and impls as named, scoped dictionaries

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[`typeclasses.md`](../design/typeclasses.md) designs classes with parameters and associated types,
named impls, superclasses, default methods, explicit universal impls, local and private impls,
and strict coherence where associated types need it.
The design is detailed, but it leaves three classes of question to a record:

- which impls are searched, which are named, and how a generic default is opted into;
- when an associated-type equation is canonical, and when it is not allowed;
- how local and private impls interact with the module layers and the sealed-head rule.

The type language is [ADR-0034](0034-canonical-type-language.md).
Data declarations, deriving, and local data are
[ADR-0035](0035-data-declarations-and-patterns.md) and
[ADR-0039](0039-deriving-equality-ordering-and-show.md).
The search algorithm and dictionaries are [ADR-0037](0037-goal-resolution-and-dictionaries.md).
This record fixes the class and impl surface, the impl table, and coherence.

## Decision Drivers

- An impl is an entity with a name, so explicit passing, diagnostics, and the IDE always have one
  ([ADR-0010](0010-stable-entity-identity.md)).
- A searched impl covers every parameter of its head;
  a universal head is a named explicit impl, not a blanket.
- A class with associated types needs one canonical equation per projection,
  so its public searched impls are strictly unique.
- A class without associated types may have alternates;
  the choice is made by the lexical layer or by an explicit entry, never by a priority.
- Adding a searched impl either makes a failing goal succeed or makes a use ambiguous;
  it never silently re-chooses.
- Associated-type equations are part of the interface only when they are public;
  a non-public equation is usable only where its head is sealed.
- The module placement rule of [ADR-0004](0004-module-system.md) is the search set:
  an impl lives next to the class, the implemented type, or a type used as a parameter.
- A class default body is compiled once, and an impl that omits it depends on the fact that it has a
  default, not on the body.
- Local and private impls are layers;
  their effect is confined to the body or the module that declares them.

## Considered Options

For impl names:

- **Every impl is named** —
  a name for explicit passing, diagnostics, and the IDE.
- **Names are optional** —
  Haskell-style brevity, with a structural identity for unnamed impls.
- **No impl names** —
  only search; explicit passing is impossible.

For generic defaults:

- **Searched blankets** —
  a head with a free parameter is a candidate of search.
- **Explicit universal impls plus covering aliases** —
  the universal impl is never searched, and the type author opts in with an alias.
- **Priorities or "most specific wins"** —
  a searched blanket with a specificity rule.

For associated types:

- **Strict uniqueness** —
  no two public searched impls for the same associated-type class may have unifiable heads.
- **Priorities or overlap resolution** —
  choose the most specific equation.
- **No associated types** —
  defer the feature.

For local and private impls:

- **Lexical layers only** —
  a local impl shadows in its block, and a private impl shadows in its module.
- **Open-scope search** —
  any impl in the import graph may participate.
- **No local or private impls** —
  explicit entries only.

## Decision Outcome

Chosen options:

- **Every impl is named.**
- **A searched impl covers its parameters; a universal head is an `explicit` impl.**
- **A class with associated types has strict uniqueness.**
- **A class without associated types allows alternates.**
- **Local and private impls are lexical layers, and their equations obey the sealed-head rule.**

### Class declarations

```text
ClassDecl =
    attributes: AttributeList
    visibility: 'pub'?
    'class'
    name: Name
    parameters: TypeParameters?
    superclasses: (':' ClassApplication (',' ClassApplication)*)?
    '='
    members: ClassMember*
    'end'
```

A class member is one of:

- `type Name[own]` — an associated type with no equation in the class;
- `type Name[own] = Ty` — a transparent class alias, not an associated type;
- `fun name[params](...) : Ty` — a required method, with no body;
- `fun name[params](...) : Ty = expr` — a default method, with a body;
- `required Formula` — the lexical required set over the methods with bodies.

A class is a namespace:
`Index::get`, `Index::Output`, `Index::Output[c, k]`.
It is neither a type nor a value:
constraints are their own syntactic layer, there is no `Constraint` kind,
and a class is not a parameter of a class in v1.
There is no `Self` type.
A class may name several superclasses, and each contributes one dictionary field.
A superclass application may be over the class's parameters and types built from them.
A cycle in the superclass graph, or a class naming itself, is a static error.

An associated type is a function of the class's parameters and of its own binders.
`Index::Output` has the class's arity; `Container::Mapped[t]` adds one own binder.
A projection is applied flat:
the class arguments first, then the associated type's own arguments.
Inside the class body, `Output` abbreviates `Index::Output[Collection, Key]`,
and `Mapped` abbreviates `Container::Mapped[c]`.
Outside, a partial projection is written with a trailing `_`.
A superclass's associated type is named through its own projection:
`Iterator::Item[c]`, `Index::Output[c, k]`.
The subclass neither redeclares it nor equates two names.
A class alias `type Output = Index::Output[c, k]` gives the type a name under the class;
it is transparent, carries no dictionary field, and an impl never provides it.
An alias may take own binders (`type Step[t] = Iterator::Step[c, t]`).

### Default methods and the required set

A `fun` with a body is a default.
An impl may omit it, and the dictionary field is the class's default.

```mlk
pub class Eq[a] =
    required (eq | neq)
    fun eq(x : a, y : a) : Bool = not(neq(x, y))
    fun neq(x : a, y : a) : Bool = not(eq(x, y))
end
```

- The default body is checked at the class declaration,
  with the class's parameters abstract, its superclass constraints in force,
  and its associated types abstract.
- The default is compiled once, like any body.
  An impl's equation reduces an associated type where the default is used.
- A default may call another member of the class, including one the impl overrides.
  The call goes through the dictionary field, so the dictionary is a knot.
- Every member without a body is required.
  The `required` declaration is a formula over the members with bodies:
  `,` is conjunction, `|` is disjunction, and `,` binds tighter.
  Parentheses group.
  A member without a body is always required; naming it in `required` is redundant and warns.
  Without a `required` declaration, no defaulted member is required.
- The required formula is lexical and part of the class's signature.
  The compiler never infers it from default bodies or their dependency graph.
  Changing a default body does not change which impls are valid;
  changing the formula does.
- A missing required member is an error at the impl.
  A default body that does not match its member is an error at the class.
- The class interface records which members have a default and the `required` formula.
  An impl that omits a member depends on that fact, not on the default body.
- A derived impl may omit a defaulted member and is checked against the formula.

### Impl declarations

```text
ImplDecl =
    attributes: AttributeList
    visibility: 'pub'?
    'impl'
    name: Name
    parameters: TypeParameters?
    context: ConstraintList?
    ':'
    head: ClassApplication
    ('=' members: ImplMember* 'end' | '=' alias: Entry)
```

An impl member is a `fun` with a body or a `type` equation.
The `= members end` form declares a dictionary;
the `= entry` form is an alias and declares no `end`.

- The modifiers are `pub` and `explicit`.
  A plain `impl` is module-private; `pub impl` raises it.
  `private` is not an impl modifier, except in a deriving clause.
- `PARAMS` declares the impl's type parameters, in the shape a `fun` uses.
  Their kinds are written or default to `Type`.
  Their `TypeVarId` owner is the impl.
- `CONTEXT` lists one named binder per constraint:
  `{ord-a : Ord[a]}`.
  A member with its own type parameters repeats them in the impl's declaration;
  the member's `TypeVarId`s are owned by the member entity.
- The head is `Class[t1, …, tn]`.
  Every argument is a pattern:
  a constructor applied to impl parameters and sub-patterns,
  a type lambda over a pattern,
  or a bare parameter.
  The variables of a head are the declared parameters and the lambda binders;
  nothing is bound implicitly.
- A parameter is **free** when every occurrence in the head's normal form is bare;
  it is **covered** when at least one occurrence is inside a constructor or a type lambda.
  A searched impl must cover every parameter.
  An explicit impl may leave a parameter free.
- A parameter may occur more than once.
  The first occurrence binds, and every later occurrence is checked against it.
  A repeated parameter is covered when any occurrence is covered.
- A context argument is a parameter of the head or a proper subterm of an argument of the head,
  in normal form.
  The context's variables must be pattern variables of the head.
  This is the syntactic Paterson condition that makes context reduction terminate.
  A derived impl's per-type binder is the exception of [ADR-0039](0039-deriving-equality-ordering-and-show.md):
  it is a constraint over a field type, because the generated body is structural.
  An explicit impl may pass a free parameter unchanged;
  it may not pass a larger type unless that type is already a proper subterm.
- The impl name lives in the module and is imported like any entity.
  Impl names are their own namespace: a dictionary is not a term.
  `use` imports an impl name into that namespace.
  A constraint binder is an entry-only namespace; an entry resolves a binder before a module
  entity of the same name.
  Search matches heads, never names.

### Associated-type equations

An impl of a class with associated types provides one equation per associated type:

```mlk
pub impl index-list[a] : Index[List[a], Int] =
    type Output = a
    fun get(xs : List[a], i : Int) : a = ...
end
```

- An equation with own binders is a type-level function of them:
  `type Mapped[t] = List[t]` is `Mapped = fn[t] => List[t]`.
  One equation serves every `t`.
- Reduction is forward-only:
  the impl is found from the class's parameters, never from the result.
  An own argument never selects the impl.
  There is no injectivity and no functional dependency in v1.
- The equation system must terminate:
  an equation may recur only on strictly smaller arguments,
  measured by the same subterm order as the context rule.
- **Where equations may live.**
  A public impl may carry equations.
  A non-public impl may carry equations only when its head is **sealed**:
  its arguments mention a type invisible outside the impl's scope —
  outside the module for a private impl, outside the body for a local one.
  The reason is canonicality:
  a stored type must mean the same everywhere it can be written.
  A sealed head cannot be written outside its scope, so no such type can depend on the equation.
- A public impl's head may not mention a type invisible outside the module.
  Every type constructor in its context and in the right-hand sides of its equations
  must be at least as visible as the impl itself.
  An equation is part of the interface, and a public equation over a private type would normalize
  to a type no reader can name.
- A constraint may ascribe an associated type by a separate equation in the same `{}` block:
  `fun first[a, i]{iter : Iterator[i], Iterator::Item[i] = a}(it : i) : Option[a]`.
  The equation is a **given**:
  inside the body `Iterator::Item[i]` reduces to `a`,
  and a caller must supply an impl with the same equation.
  Its subject is the class application `Iterator[i]`, the type of a binder in the same block.
  The subject's arguments are parameters of the signature or types built from them in normal form;
  a closed subject is not allowed.
  The ascription is checked after the impl is selected, not used to choose it.
- An `impl` argument carries no associated-type ascription;
  its hidden type has no name for the left side. The named form is used instead.
- A class alias is not an associated type and never appears as an impl equation.

### Explicit universal impls and aliases

A searched impl must cover its parameters.
The generic default is an **explicit** impl:

```mlk
pub explicit impl to-string-all[a]{show-a : Show[a]} : ToString[a] =
    fun to-string(x : a) : String = show{show-a}(x)
end
```

- Its head may have free parameters.
- It is never a candidate of search.
  Its name is imported and passed like any impl name; the name is the only direct use.
- Its context is supplied by the entry's `{}` list,
  or discharged at the use site when the entry leaves it open.
- It may not be used for a class with associated types:
  two explicit equations could give one projection different results.
- The type author opts in with a covering alias whose right side is an entry:

```mlk
pub impl to-string-person : ToString[Person] = to-string-all[Person]{show-person}
```

The alias's head must be covering.
The alias is an ordinary searched impl; its target is not searched.
A public alias of a searched impl is not allowed, because it would add a second candidate for the
same head.
A public alias of an explicit impl is allowed.
The alias declares one dictionary, not a member list; it carries no `end`.
Its entry is resolved at the alias's declaration, not at each use.

### Constrained functions and `impl` arguments

A function may bind its constraints between its type parameters and its value parameters:

```mlk
fun sort[a]{ord-a : Ord[a]}(xs : List[a]) : List[a] = ...
```

- A constraint binder is `name : Class[args]` or an associated-type equation
  `Projection[args] = Ty` in the same block.
- A call writes its slots in the order the declaration binds them:
  `[]` types, `{}` dictionaries, `()` values.
  An omitted binder is inferred by search.
  An equation adds no entry; it constrains the binder whose type is its subject.
- A constrained function is not a value; only a call discharges its constraints.
  Capturing a dictionary at value creation is deferred.
- Constraint binders live in their own namespace: a binder is not a value and not a type,
  and only an entry names it.

An argument may hide its type behind `impl`:

```mlk
fun consume(iter : impl Iterator) : ...
// is fun consume[i]{iter : Iterator[i]}(iter : i) : ...
```

- The argument is universal like any other: the caller picks the type.
  It is not the opaque result type of [ADR-0037](0037-goal-resolution-and-dictionaries.md).
- The bound takes its name and its location from the parameter,
  so the body can pass it on (`next{iter}(it)`) and a printed derivation can write it.
  It comes after the written binders, in parameter order.
- A parameter carrying `impl` is named, carries one class, and `impl` stands at the top of its type.
  A second class, a nested `impl`, or a wildcard parameter is written in the named form.
- An `impl` argument carries no associated-type ascription;
  the named form writes the ascription as a separate equation.
- The hidden type's kind is the kind of the class's first parameter,
  and its position is after the written type parameters.
  The class's first parameter is the implementing type;
  `impl Index[Int]` hides the collection of `Index[Collection, Key]` and fixes `Key = Int`.

### Placement, local impls, and private impls

Public impls keep the placement rule of [ADR-0004](0004-module-system.md):
next to the class, next to the implemented type, or next to a type used as a parameter.
The search set of [ADR-0037](0037-goal-resolution-and-dictionaries.md) is exactly that set.

A **local impl** is a declaration in a `local` block:

```mlk
fun leaderboard(people : List[Person]) : List[Person] =
    local impl by-score : Ord[Person] =
        fun compare(x : Person, y : Person) : Ordering = ...
    end in
    people->sort()
```

- A local impl is visible in the block's items and in its `in` expression.
  It is not visible to the end of the enclosing body.
- The context namespace of a body is lexical, like a value's.
  Shadowing is forbidden: a declaration may not reuse a name visible at its position.
  Two sibling `local` blocks may each declare the same name.
  A local impl may share a name with a module impl;
  the module impl remains path-nameable.
- A local impl is nearer than private and public search layers in its scope,
  but not nearer than the caller's assumptions.
- A local impl of a class with associated types needs a head sealed to the body:
  a nominal local data type declared in the same block.
  The head's variables are the impl's own parameters;
  a local impl does not capture a type parameter of the enclosing function.
  A type parameter is not a sealed head, because a call can instantiate it to a public type
  whose public impl has a different equation.
  A module-private type is not sealed to the body; a local impl for it is a private impl.
- A local impl's superclass search uses the body's layers.
- A **private impl** is a plain `impl` without `pub`.
  It is module-visible, participates in search only in this module's bodies,
  and shadows public searched impls of the same class in this module.
  A non-public impl of a class with associated types needs a sealed head.

An alias of a searched target must be nearer than the target:
a local alias may target any impl; a private alias may target a public impl;
a private alias of a private impl in the same module is a duplicate.
A public alias of a searched impl is not allowed.
A public alias of an explicit impl is a searched dictionary for its head.
An alias adds no equations, so it needs no sealed head even for an associated-type class.
An alias may not be more visible than its target.
Its entry is resolved at the alias declaration, with that module's layers.
A closure may capture the dictionary a local or private impl resolves to, like any value
([ADR-0026](0026-closure-representation.md)).

### Coherence

There are two regimes:

- **A class with associated types requires strict uniqueness.**
  No two public searched impls for the same class may have unifiable heads.
  A project-wide pass checks this over the impl tables in interfaces.
  A sealed non-public impl is in no interface;
  an overlap with it is an ambiguity at the use, never a silent choice.
- **A class without associated types allows alternates.**
  Several impls may match one goal;
  the choice is made by layer and by explicit passing.
  There are no priorities, no "most specific wins", and no backtracking.
  An ambiguity that no layer and no explicit argument resolves is an error.
  At a use site that can write an entry, it is always resolvable, because every impl is named.
  A superclass search at an impl declaration has no entry,
  so an ambiguity there is the declaration author's to fix.

Adding a searched impl therefore does one of two things to code that already compiles:

- makes a previously failing goal succeed;
- makes a use site ambiguous.

An explicit impl changes no resolution; it adds a name for an entry or an alias.
A local or private alias is a layer, so its addition changes resolution only in its module or body.

The project-wide check runs after canonical types are known,
because overlap is judged on normal forms ([ADR-0038](0038-identity-interfaces-incrementality.md)).
It reads impl tables and class interfaces, never bodies.
If a public overlap is found, compilation fails; the canonical form used to report it is
deterministic, but no code is generated from an incoherent set of equations.

### What this record does not decide

The search layers, matching, flexible goals, explicit entries, dictionaries, and opaque packages are
[ADR-0037](0037-goal-resolution-and-dictionaries.md).
The identity and interface schema are [ADR-0038](0038-identity-interfaces-incrementality.md).
The derived impls are [ADR-0039](0039-deriving-equality-ordering-and-show.md).
The runtime representation of a dictionary is [ADR-0040](0040-representation-of-data-and-dictionaries.md).

## Positive Consequences

- Every impl has a name, so an ambiguous site can always be made explicit.
- A searched impl cannot match every goal of its class;
  the generic default is explicit and opted into by a one-line alias.
- Associated-type equations have one canonical result, and a public overlap is a project error.
- Default methods are dictionary construction, not search;
  adding one cannot make an existing use ambiguous.
- Local and private impls are lexical overrides:
  explicit, named, bounded, and invisible outside their scope.
- The impl table is a function of interfaces, so checking a body does not read another body.

## Negative Consequences

- A universal default costs one alias per type, and a multi-parameter class costs one per column.
- A class with associated types cannot have alternates;
  a second view needs a newtype wrapper or a new nominal type.
- A private impl of a public type is not visible outside its module;
  a test cannot install an alternate impl for a standard collection.
- Local impls of associated-type classes are available only with local data.
- The project-wide uniqueness pass is a sequential whole-project step;
  it is paid when an impl table changes, not when a body changes.

## Links

- The type language is [ADR-0034](0034-canonical-type-language.md).
- Data declarations and local data are [ADR-0035](0035-data-declarations-and-patterns.md).
- Goal resolution and dictionaries are [ADR-0037](0037-goal-resolution-and-dictionaries.md).
- Identity, interfaces, and the project-wide passes are
  [ADR-0038](0038-identity-interfaces-incrementality.md).
- Deriving is [ADR-0039](0039-deriving-equality-ordering-and-show.md).
- Representation is [ADR-0040](0040-representation-of-data-and-dictionaries.md).
- The design is [`typeclasses.md`](../design/typeclasses.md) §§4–6, 8, 9.
- The first implementation touches [`mlkc-hir-def`](../../crates/mlkc-hir-def),
  [`mlkc-resolve`](../../crates/mlkc-resolve), and [`mlkc-typeck`](../../crates/mlkc-typeck).
