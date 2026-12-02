# Type classes and higher-kinded types: design notes

- Status: design notes.
  This is not an ADR: it is the material an ADR is to be written from ([ADR-0001](../adr/0001-adr-process.md)).
- Nothing here is normative until a record states it;
  syntax in the examples is a sketch for the grammar and parser ADRs to refine.
- Vocabulary: [the glossary](../architecture/glossary.md).

## 1. Context

The language states the goal in [the README](../../README.md):
ergonomic type classes and higher-kinded types,
with a _blazingly fast_ compiler and strong support for incremental compilation and IDE features.
The theoretical basis is System Fω:
types may abstract over types and over type constructors,
applications are curried,
and a class constrains a type constructor of some ground kind.

The compiler architecture fixes the shape of the answer more than the theory does:

- a resolved type is a self-contained value compared structurally,
  and a check reads only interfaces ([ADR-0017](../adr/0017-resolved-types.md), [ADR-0016](../adr/0016-inter-module-resolution.md));
- the unit of work is a body, the granularity is the module,
  and the driver keys every value by what it read ([ADR-0004](../adr/0004-module-system.md), [ADR-0008](../adr/0008-compiler-driver.md));
- a pass is pure, total, and never reads a file system, a clock, or a global table ([ADR-0009](../adr/0009-pass-contract.md));
- a value is one tagged word, and there is no monomorphization ([ADR-0018](../adr/0018-values-as-words.md)).

Two properties are taken as requirements throughout:

- **An interface is a function of a module's own text and signatures.**
  The interface pass must never read a body ([ADR-0016](../adr/0016-inter-module-resolution.md)).
- **Adding an impl never silently changes the meaning of code that already compiles.**
  It either makes a previously failing goal succeed,
  or it turns a use site into a reported ambiguity.
  The only exception is a local or private impl,
  whose effect is confined to the body or the module that declares it.
  "Meaning" here is resolution: which impl a goal selects.
  A change to a body — a private impl's or a public one's — can change runtime behavior
  without changing any resolution; that is ordinary code change, not the property this section states.

A note on words: _impl_ is the surface keyword for what Haskell calls an instance;
_head_ is the class application an impl is written for;
_dictionary_ is the runtime record a class compiles to.

## 2. Goals and non-goals

Goals:

- Use sites as in Haskell: `xs->sort()`, `show(x)`, `r->map(f)` need no dictionary and no annotation.
- Lexical kinds: no kind inference, no kind variables, every kind written where it matters.
- A closed, bounded, first-order search for every goal.
- Strict coherence where a type-level equation needs it; loud ambiguity everywhere.
- Incrementality: the search reads a small, statically known set of interfaces,
  and a failed search still depends on the tables it read.
- Escape hatches: impls are named, and one can be passed at a call site explicitly;
  a generic default is published as an explicit impl and opted into by a covering alias.
- Default methods: a class `fun` may carry a body; an impl may omit it;
  the class's lexical `required` set is checked (§8.1).

Non-goals of the first version (each one is in §12):

- kind polymorphism; kind inference; kind-level abstraction beyond `fn[t] => …` in types;
- overlapping impls with priorities; type defaulting; "most specific wins";
- searched universal impls (blankets); a generic default is an explicit impl (§5.5, §12);
- functional dependencies; injectivity of associated types;
- `DefaultSignatures`; law checking;
- effect handlers as implicit arguments; dynamic dispatch.

## 3. The type language

### 3.1 Kinds are lexical and ground

A kind is `Type` or an arrow `k -> k` (right-associative); it is ground — it has no variables.
A parameter may carry a kind annotation, and an omitted kind means `Type`:

```mlk
pub class Functor[F : Type -> Type] =
    fun map[a, b](xs : F[a], f : a -> b) : F[b]
end

pub data Result[ok, err]         // both parameters default to Type
```

Kind checking is bottom-up with no metavariables:

- an application of a constructor of kind `k1 -> k2` to an argument of kind `k1` has kind `k2`;
- anything else is an error at that node;
- every binder — a `data` parameter, a class parameter, an associated type's own binder (§4),
  a `fun` parameter, an impl parameter (§5.1) — has its kind written, or `Type` by default;
  a use never determines a kind.

There is no unification of kinds, no kind metavariables, and no defaulting.
A kind annotation is written `Name : Kind` — the `:` of a parameter annotation —
so the shape is `[F : Type -> Type]`; `::` is rejected, it is path syntax.

Kind polymorphism is deliberately deferred (§12).

### 3.2 Application, arity slots, the curried core

The surface writes an application flat: `Name[t1, …, tn]`.
`n` must be the declared arity of the constructor — the number of its parameters
(for a type variable, the number of arrows in its kind).
A trailing `_` marks an argument that is not supplied:

```mlk
Result[Int, _]      // App(Result, Int): kind Type -> Type
C[a, _, _]          // App(C, a), for a C of arity 3
Pair[_, _]          // the constructor itself; legal, and it warns as redundant
```

So `Result[Int]` is an arity error:
the written slots number the declared arity exactly,
and the `_` slots are what makes a partial application writable at all.

The purpose of the slot count is diagnostics.
When `Result` gains a third parameter,
every `Result[Int, _]` and every `Result[Int, String]` becomes an arity error _at the mention site_,
not a silent re-interpretation somewhere later.
An application whose slots are all `_` is the constructor itself:
it is not an error, and it warns as redundant.

The surface arity of a type-level function is the number of its binders:
a data type's parameters, an alias's parameters, a lambda's binders,
a class's parameters plus an associated type's own binders, for an associated type (§4).
A type variable has no binders, so its arity is the number of arrows in its kind.
An alias's kind may have more arrows than it has parameters:
`Reader` has one parameter and kind `Type -> Type -> Type`,
and `Reader[r]` is the full application of the alias, of kind `Type -> Type` (§3.5).

The arrow is the built-in whose partial application is idiomatically written as `Reader[a]`;
`(->)[a, _]` is legal but noisy, and `(->)[a]` is an arity error.
The prelude's builtin `Reader` alias (§3.5) spells the same type as `Reader[a]`.
The slot rule stays for source-declared constructors;
a diagnostic for `(->)[a]` or `(->)[a, _]` suggests `Reader[a]`.

Holes are trailing only.
A hole before a supplied argument (`Result[_, Int]`) could only mean an abstraction,
and the language has no implicit lambdas;
the error suggests the lambda form: `fn[ok] => Result[ok, Int]`.
A `_` is a slot and not a type: where no argument list gives it a slot — `fun f(x : _)` —
it is an error, and the inference placeholder is `?` (§3.6).

Under the hood every application is a curried spine, and types are System Fω terms.
The surface never makes the user write the spine;
the theoretical reading of `Result[Int, _]` is `App(Result, Int)`,
which η-converts with `fn[e] => Result[Int, e]` but is not sugar for it.

A call's `[]` and an entry's `[]` are not applications:
they instantiate the callee's parameters and write a prefix, from the front (§10.1).
The other hole is not structural: `?` is an inference placeholder, not an unsupplied slot (§3.6).

### 3.3 Explicit type lambdas

`fn[t : Type] => T` is the only way to abstract a parameter that is not a trailing one,
and the only form of a type-level lambda there is:

```mlk
// the ok-functor of Result[ok, err]:
pub impl functor-result-ok[e] : Functor[fn[t] => Result[t, e]] = ... end
```

`Result[Int, _]` abstracts the last parameter (here `err`);
`fn[t] => Result[t, e]` abstracts the first (here `ok`).
The two are different functions, not two spellings of one:
only the first has a spine form, and only the second expresses an abstraction the slots cannot.
Writing the first as a lambda (`fn[e] => Result[Int, e]`) means the same thing
and normalizes back to the spine (§3.4).

### 3.4 Normalization and canonical forms

A resolved type is kept in canonical form, which is the identity of the type:

- **β**: a lambda applied to arguments substitutes;
- **η**: `fn[t] => F[t]` with `t` not free in `F` normalizes to `F`;
  in particular a partial application is a spine, not a lambda;
- **equation**: `Index::Output[List[String], Int]` reduces to `String`
  when the head determines the impl (§4);
  otherwise the application is _stuck_ and stays neutral until the head is known.

Termination holds:

- the type-level lambda calculus of Fω is strongly normalizing on well-kinded terms,
  and kind checking guarantees well-kindedness;
- type aliases are non-recursive (§3.5);
- impl equations form a terminating rewrite system (§4).

Confluence follows from the uniqueness rule for classes with associated types (§6):
a public overlap is a project-wide error, and an overlap with a sealed impl is an ambiguity at the use,
never a choice — so a type that has a normal form has one result.
It is what makes a stored `Ty` canonical and structural equality sound ([ADR-0017](../adr/0017-resolved-types.md)).

Normalization is a function of the type and of the impl tables visible where the type is written,
and a non-public equation only ever applies to a head that no wider scope can write (§4),
so every scope that can write a type computes the same normal form for it.

A resolved type is the `Ty` value of [ADR-0017](../adr/0017-resolved-types.md),
and this design needs these variants:
`Ty::Error`, `Ty::Adt { adt, args }`, `Ty::Param(TypeVarId)`, `Ty::Fn { params, ret }`,
`Ty::Arrow`, `Ty::Lam { binder: BoundVar, kind: Kind, body }`,
`Ty::App { fun: Box<Ty>, args: Vec<Ty> }`, `Ty::Project { class, assoc, args }`,
and `Ty::Opaque(EntityLoc<OpaqueLoc>)`.
`BoundVar` is a de Bruijn index, so alpha-equivalence is structural and no binder is owned
by an external entity; the printer generates names, and a source name stays in the HIR.
`Kind` is `Type` or an arrow and is stored on a lambda binder.
ADR-0017's sentence "the representation does not change" is to be clarified in the record:
it states the self-contained invariant, not the absence of new variants.

### 3.5 Type aliases

Aliases exist and are ordinary: transparent, parameterized, non-recursive.
Alias syntax is `pub? type Name[params] = Ty`.
The parameters default to `Type`; the alias's kind is the kind of `Ty`;
visibility follows the module system, and the parameter list is explicit for the same
`TypeVarId` reason as any binder (§3.1).
The current grammar has no `type` item; the grammar and parser ADR add it.

```mlk
type Stack = List[Int]
type Entry = Result[String, Int]
```

Expansion happens when a type is resolved, and a cycle in the alias graph is a static error.
Recursive types are `data` (nominal) and never aliases;
that is the only restriction an alias carries.
An alias is part of an interface and means the same in every module that imports it.

#### The builtin `Reader` alias

The prelude declares the partial arrow once, as an ordinary alias with a compiler marker:

```mlk
#[builtin]
pub type Reader[r] = fn[a] => r -> a
```

`Reader` has one parameter and kind `Type -> Type -> Type`:
`Reader[r]` is the full application of the alias and denotes the partial arrow (the reader),
`Profunctor[Reader]` and `Category[Reader]` use the alias as a binary constructor,
and `Functor[Reader[r]]` is the reader functor.
The alias is transparent like any other: typing never depends on the marker.

`#[builtin]` is reserved for the prelude; the compiler's builtin set is closed,
and a user declaration cannot carry it.
The marker tells the compiler that this alias is the canonical name for the partial arrow:
it can suggest `Reader[a]` for `(->)[a, _]`,
and it prints `Reader[r]` instead of unfolding the alias in diagnostics.
Whether user aliases are unfolded in diagnostics is a separate policy;
`#[builtin]` is not a general "do not unfold" attribute.

### 3.6 The inference placeholder

There are two holes in the syntax of a type, and they are different things:
`_` is structural — an unsupplied slot of an application, which makes a partial application (§3.2) —
and `?` is the inference placeholder: a use-site metavariable the checker solves for.

```mlk
r->map[fn[t] => Result[t, ?]](f)  // the ok-functor; the err is solved by the equation at the site
ord-map[?, String]                   // for `impl ord-map[k, v] : Ord[Map[k, v]]`: v pinned, k solved
```

- The expected kind of a `?` is the kind of the position it stands in, so kinds stay lexical (§3.1).
- A prefix of an instantiation list cannot say what a slot left open _before_ a written one says;
  a `?` says it (§10.1). A trailing `?` says what an omitted tail says — `f[Int, ?]` is `f[Int]` —
  and, like the all-bare application of §3.2, it is legal and warns as redundant.
- Placement: a `?` may stand where a _body_ writes a type —
  the `[]` list of a call, the `[]` list of an entry (§10.1), and inside a type written there;
  a local `let` annotation, if the language grows one, is a body's type the same way.
  It may not stand in a signature — a `fun` parameter or return type, a class member's,
  or a local declaration's, for now (§9) — nor in a `data`, a `class`, or an impl head:
  a signature is interface content, and an interface is a function of the text, never of a body (§1),
  and a head is a pattern, not a use site.
- Nothing survives: a stored type never contains a `?` (§3.4).

Today the grammar's inference placeholder is `_` (`InferType = '_'`);
this design gives `_` the structural meaning of §3.2 and moves inference to `?`.
Adopting it is a breaking syntax change:
every current `_` in a type annotation becomes `?`,
and a `_` outside an argument list becomes an error.
The grammar and the fixtures change with the type-language ADR.

## 4. Associated types

A class may declare associated types:

```mlk
pub class Index[Collection, Key] =
    type Output
    fun get(collection: Collection, key: Key): Output
end

pub class Container[c] =
    type Element
    type Mapped[t]
    fun map[t](xs : c, f : Element -> t) : Mapped[t]
end
```

An associated type is a function of the class's parameters and of its own binders.
`Index::Output` has arity equal to the class's arity and lives in the class's namespace.
A declaration may add own binders: `type Mapped[t]` gives the associated type the kind `Type -> Type`
(an own binder defaults to `Type`; `type G[f : Type -> Type]` has kind `(Type -> Type) -> Type`),
and the projection has arity `class arity + own arity`.
An associated type is applied flat (§3.2): the class's arguments first, the own arguments after them,
in one slot list — `Index::Output[List[String], Int]`, `Container::Mapped[c, t]`.
`Container::Mapped[c][t]` is not a type: the projection is one constructor, and the slots count its
whole arity.
Inside the class body, `Output` abbreviates `Index::Output[Collection, Key]`,
and `Mapped` abbreviates `Container::Mapped[c]` — the projection at the class's parameters,
of the kind of the own binders — so `Mapped[t]` is `Container::Mapped[c, t]`.
Outside, the same function is written with its slot: `Container::Mapped[c, _]` (§3.2).
A superclass's associated type is named by its own projection — `Iterator::Item[c]`,
`Index::Output[c, k]` — and a class alias `type Item = ...` names one under the class's
namespace (§8.1).

An impl gives the equation:

```mlk
pub impl index-list[a] : Index[List[a], Int] =
    type Output = a
    fun get(xs : List[a], i : Int) : a = xs->List::nth(i)
end

pub impl container-list[a] : Container[List[a]] =
    type Element = a
    type Mapped[t] = List[t]
    fun map[t](xs : List[a], f : a -> t) : List[t] = xs->List::map(f)
end
```

The equation means: for every `a`, `Index::Output[List[a], Int]` reduces to `a`,
and `Container::Mapped[List[a], t]` reduces to `List[t]`.
An equation with own binders is a type-level function of them:
`type Mapped[t] = List[t]` is `Mapped = fn[t] => List[t]`, one equation for every `t`,
not a family of equations indexed by the argument.
The binders are the class's own binders, in order and of the declared kinds;
the names may differ, and the surface arity must match.
Reduction is forward-only:
the impl is found from the class's parameters (the head), never from the result,
and an own argument never selects the impl.
There is no injectivity and no functional dependency in the first version (§12).

The equation system must terminate:
an equation may only recur on strictly smaller arguments,
measured by the same subterm order that §5.3 puts on contexts.
With the uniqueness rule (§6) and the seal below, it is also confluent,
so reduction has one result independent of reduction order.

**Where equations may live.** In a public impl, or in a non-public impl whose head is _sealed_:
its arguments mention a type invisible outside the impl's own scope —
outside the module for a private impl, outside the body for a local one.
The reason is canonicality: a stored type must mean the same everywhere it can be written.
A sealed head cannot be written outside its scope, so no type written there can depend on the equation;
inside, every body sees the same tables (a private impl),
or the head names a type that no other body has (a local one).
A public impl's head may not mention a type invisible outside the module:
publishing it would leak the type and break the seal.
The same visibility binds the rest of a public impl:
every type constructor in its contexts and in the right-hand sides of its equations
must be at least as visible as the impl itself.
An equation is part of the interface, and a public equation over a private type
would normalize to a type no reader can name.

A constraint may ascribe an associated type by a separate equation in the same `{}` block:
`fun first[a, i]{iter : Iterator[i], Iterator::Item[i] = a}(it : i) : Option[a]`.
The equation is a _given_: inside the body `Iterator::Item[i]` reduces to `a`,
and a caller discharging the constraint must satisfy it —
the impl chosen at the call must have the same equation.
Its subject is the class application `Iterator[i]`, the type of a binder in the same block;
the equation is attached to the application, not to the binder's name.
The equation is scoped to the signature that writes it:
the subject's arguments are parameters of that signature, or types built from them in normal form —
never a closed type.
A closed subject would be a global equation and would need the uniqueness rule of §6;
the given exists only for a subject whose free parameters are bound by this signature,
so no type outside can write the same subject.
The ascription is checked after the impl is selected, not used to choose it:
the head match and the layers decide, and a mismatched equation is an error.
This keeps the associated-type search's no-fall-through rule (§7).
The interface carries the fact (§3.4).
It obeys the termination rule above, like any equation.

A class body names a superclass's associated type through its projection (§8.1);
a class alias `type Name = Ty` names one transparently, without an equation,
and is not an associated type: an impl never provides it.

What remains inexpressible, and the workarounds:

- **No unpublished view of a published type.**
  A private impl for `List` cannot give it a second `Output`:
  the head is nameable everywhere, so the equation would make the type mean two things.
- **No scope-dependent view of an existing type under a class.**
  One collection type cannot be an `Index` with two different `Output`s in one scope.
- **No test-only impl of a production type.**
  A test cannot install its own `Index` for a standard collection;
  a type the test module declares itself is sealed, so its impl is allowed.

Workarounds, in order of preference:

- a newtype wrapper: a nominal view with its own public impl
  (`data TableView = ...` in the module that wants the other `Output`);
- an explicit record of functions passed by value, when the class machinery is not the point.

## 5. Impls

### 5.1 Syntax and names

```mlk
pub impl ord-int : Ord[Int] = ... end
pub impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] = ... end
```

An impl is `impl NAME[PARAMS]{CONTEXT} : HEAD = MEMBERS end`.
The body is opened by `=` and ended by `end`; the members are `fun` and `type` declarations,
and a `fun` member carries no `end` of its own.
A member with its own type parameters repeats them in the impl's declaration
(`fun map[a, b](...)`);
their `TypeVarId` is owned by the member entity —
the class's member declaration for a default, the impl's member declaration for an override —
and the checker compares the member types after substituting the impl's head.

`:` is the separator the language uses for "a name and what it is":
a parameter (`x : Int`), a kind (`F : Type -> Type`), a constraint binder (`ord-a : Ord[a]`).
An impl reads the same way — `ord-int` names an `Ord[Int]` dictionary —
and so does the superclass line of a class, `class Ord[a] : Eq[a]`:
an `Ord` dictionary carries an `Eq` one (§8.1).
`CONTEXT` writes each constraint as a binder, the same shape a function uses (§8.2).

`PARAMS` declares the impl's type parameters, in the same shape a `fun` uses;
their kinds are written or default to `Type` (§3.1).
The list matters for stability:
a type parameter is identified by the entity that owns it and its index in that entity's declaration
([ADR-0017](../adr/0017-resolved-types.md)),
so writing the binders keeps the index independent of where the head happens to mention the parameter.
The modifiers are `pub` (visibility, §9) and `explicit` (not searched, §5.5).
Visibility follows the module system: a plain `impl` is module-private, and `pub impl` raises it.
The examples write `pub impl` for the impls the prelude or another module is meant to export;
the class, data, and alias snippets follow the same rule.
`private` is not an impl modifier: the absence of `pub` is the private spelling, except in a
deriving clause, where `private` lowers the derived impl (§5.6).

An impl whose right-hand side is an entry instead of a member list is an **alias** (§9):
`impl NAME[PARAMS]{CONTEXT} : HEAD = target[types]{entries}`, with no `end`,
because it declares one dictionary, not a list of members.
The parameter and context lists belong to the alias; the entry supplies the target's.

The name lives in the module, like any entity, and is imported like one.
Impl names are their own namespace: a dictionary is not a term, so `let d = ord-int` is a name error,
and `use` imports an impl name into that namespace, not into values or types.
A constraint binder is another, entry-only namespace; an entry resolves a binder before a module entity
of the same name (§10.1).
The name is not used by the search: search matches heads.
A name is what explicit passing (§10.1), diagnostics, and the IDE use.

**Recommendation: every impl is named.** Arguments:

- explicit passing is total for module impls: every module impl can be named at a call site,
  including when it is shadowed by a nearer layer;
  a local impl is nameable in its scope; the lexical context namespace forbids a binder of the same name (§9);
- identity is uniform: an impl is an entity with a name ([ADR-0010](../adr/0010-stable-entity-identity.md)),
  not a special case with a structural key;
- diagnostics and the IDE always have a name;
- the alternative leaves some impls unnameable, and hence unpickable at an ambiguous site.

The cost is one identifier per impl.
The alternative — optional names, Haskell-style — keeps brevity
but splits identity into nominal and structural
and must answer "which impl is this?" for the unnamed ones by description.

### 5.2 Heads and pattern variables

A head is `Class[t1, …, tn]`, and every `ti` is a _pattern_:
a constructor applied to the impl's parameters and sub-patterns,
a lambda `fn[t] => …` over a pattern,
or a parameter of the impl — a _bare_ occurrence.
The variables of a head are the impl's declared parameters (§5.1)
and the binders of a `fn`; nothing is bound implicitly.

```mlk
pub impl show-pair[a, b]{show-a : Show[a], show-b : Show[b]} : Show[Pair[a, b]] = ... end
pub impl functor-result-ok[e] : Functor[fn[t] => Result[t, e]] = ... end
pub impl elements-list[a] : Elements[List[a], a] = ... end
pub impl keyed-map[k, v] : Keyed[Map[k, v], k] = ... end
```

A parameter is _free_ when every occurrence of it in the head, compared in normal form (§3.4), is bare;
it is _covered_ when at least one occurrence is inside a constructor or a type lambda.
A **searched** impl must cover every parameter of its head (§5.5);
an **explicit** impl may leave a parameter free.

Restrictions (the coherence-friendly subset):

- every declared parameter of a **searched** impl occurs in the head's normal form;
  one that occurs only in the context cannot be inferred from a goal,
  so the impl could never be selected.
  An **explicit** impl may declare a parameter that occurs only in its context:
  the impl is selected by name, and the entry's `[]` list supplies the parameter;
- a parameter may occur more than once in the head — it is how a relation says
  that two positions hold the same type; the first occurrence binds, the others are checked (§7.1);
  a repeated parameter is covered when any of its occurrences is covered:
  `Elements[List[a], a]` and `Keyed[Map[k, v], k]` are, `Into[a, a]` is not;
- a `fn` in a head wraps a pattern again, so it cannot make a variable a head:
  `fn[t] => Result[t, e]` is a pattern, `fn[t] => f[g[t]]` is not
  (matching under it stays first-order; composition of constructors is a `data` wrapper, as in Haskell).

### 5.3 Contexts

The `{}` block of an impl lists the dictionaries this one is built from,
the same way a constrained function binds its own (§8.2):
one named binder per constraint.
Every argument of a constraint is either a parameter of the head or a _proper subterm_
of an argument of the head, in normal form;
the constraint's variables must be pattern variables of the head:

```mlk
pub impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] = ... end  // ok: a is a proper subterm of List[a]
pub impl elements-list[a]{ord-a : Ord[a]} : Elements[List[a], a] = ... end  // ok: a is under List[a]
pub impl show-list[a]{s-la : Show[List[a]]} : Show[List[a]] = ... end  // rejected: not smaller
```

This is a conservative, syntactic version of the Paterson conditions;
it guarantees that context reduction and impl search terminate.
A later version may relax it deliberately; the first version does not.

A searched impl's parameters are covered (§5.2),
so every context argument is a proper subterm of the constructor that covers it,
and the measure shrinks.
An explicit impl (§5.5) may pass a **free parameter** on unchanged (`Show[a]`):
its entry is written by the caller, and the caller supplies that dictionary (§10.1),
so there is no search to terminate.
It may not pass a larger type (`Show[List[a]]`) unless `List[a]` is a proper subterm of the head:
an entry that left such a goal open would search a context larger than the head,
and the search could grow.

The block does not name every dictionary an impl is built from:
an impl of a subclass also carries the dictionaries of the superclasses,
and the subterm condition leaves no way to ask for one when it is not a proper subterm.
An explicit universal impl may bind such a dictionary in its `{}` list;
its entry then supplies it (§5.5, §10.1).
For the others, those are found by search **when the impl is declared**, in its module, with that module's layers:

```mlk
// impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] is built as
//   ord-list(ord-a) = { compare = …, eq = eq-list(ord-a.eq) }
```

The chosen impl is applied to the superclass projections of the context's dictionaries,
and the choice lives in the impl's body, not in its interface table:
the reads are keyed (§7.6), so a new impl re-checks this body and leaves its users alone.
A public impl's superclass dictionaries must be at least as visible as the impl itself;
otherwise a public dictionary would embed a private one, and the search for the superclass goal
would fail outside the module while the subclass impl is usable.
A search that fails, or that finds two matches in one layer, is an error at the declaration.
The fix for an ambiguity between **public** impls is a private impl in this module,
which shadows them (§9);
an ambiguity inside one layer — two private impls, or two local impls in one scope —
is not fixed by another impl of the same kind.
The chain is built the same way, level by level (`class C[a] : Ord[a]` finds `Ord` first).

### 5.4 Placement

Public impls keep [ADR-0004](../adr/0004-module-system.md)'s placement rules:
an impl lives next to the class, next to the implemented type,
or next to a type used as a parameter.
The search set of §7.2 is exactly the set of modules those rules allow,
so the rule and its consumer cannot drift apart.
Every searched impl has a constructor or a type lambda in the normal form of its head (§5.2),
so its module is one of the modules §7.2 computes from the goal.

Local and private impls are scoped and do not violate this:
their effect never leaves the body or the module that declares them.

### 5.5 Covering heads and explicit universal impls

A searched impl's head must cover its parameters (§5.2):
in the head's normal form, every parameter occurs inside a constructor or a type lambda.
A head with a free parameter matches an unbounded family of goals —
a _universal_ impl — and the language does not search such a head.
The reason is the one §6 states:
a universal candidate would match every structural impl its head unifies with,
so either every use in that family becomes ambiguous or a priority rule decides;
both are worse than writing the choice down.

The generic default is still expressible, as an **explicit** impl.
An explicit impl is declared like any other and marked `explicit`:

```mlk
pub explicit impl to-string-all[a]{show-a : Show[a]} : ToString[a] =
    fun to-string(x : a) : String = show{show-a}(x)
end

pub explicit impl encode-json-any[a]{to-json-a : ToJson[a]} : Encode[a, Json] =
    fun encode(x : a) : Json = to-json{to-json-a}(x)
end

pub explicit impl into-refl[a] : Into[a, a] = ... end
```

- Its head may have free parameters; the entry that names it supplies them (§10.1).
- It is never a candidate of search (§7.2).
  Its name is imported and passed like any impl name;
  the name is the only way to use it.
- Its context is supplied by the entry's `{}` list,
  or discharged at the use site when the entry leaves it open.
- It follows the ordinary visibility rules; a published default is `pub`.
  A diagnostic of a matching goal names it (§7.4).
- It is for a class **without** associated types:
  with associated types, two explicit impls could give `Output` different equations,
  and reduction would stop being canonical (§4, §6).

The type author opts in with an alias (§9) whose head is covering and whose dictionary is the explicit one:

```mlk
pub impl to-string-person : ToString[Person] = to-string-all[Person]{show-person}
pub impl encode-person-json : Encode[Person, Json] = encode-json-any[Person]{to-json-person}
pub impl into-person : Into[Person, Person] = into-refl[Person]
```

The pattern also works for a family with a covering head:

```mlk
pub impl to-string-list[a]{show-a : Show[a]} : ToString[List[a]] =
    to-string-all[List[a]]{show-list[a]{show-a}}
```

This opts the whole family in; the explicit default's context is supplied by the applied entry.
Only a free parameter costs one line per type, because a free head is not searched (§5.2).
The alias's head must be covering for the same reason:
a free head would be a searched universal impl (§5.2, §9).

This is not a new lookup rule:
the right-hand side is an entry (§10.1), the left-hand side is a covering head,
and search sees one ordinary impl.
The type author writes the choice once;
a consumer who wants another dictionary writes an entry or a module alias (§9).
A public impl of this shape whose target is explicit is allowed:
it adds a searched dictionary for its head;
if another one matches, the usual ambiguity rule applies (§6).

What this buys and costs:

- the class author can publish a generic default without making every structural impl ambiguous;
- adding an explicit impl never changes a successful resolution —
  it is reachable only by name (§6);
- the type author pays one line per implementation, not one per use;
  a multi-parameter class pays one line per (type, column) pair,
  which is the price of not having a searched blanket;
- a searched impl with a free parameter is rejected at its declaration,
  with the fix "cover the parameter, or make the impl `explicit`".

The term **blanket** is not used for a searched impl in this version:
there is no searched head that matches every goal of its class.
A searched default — a universal head that search may pick when no structural impl matches —
is a possible later feature with its own semantics; §12 records it and its cost.

### 5.6 Derived impls

A `data` declaration may derive impls for the classes the compiler knows how to derive,
and one clause names them — `NAME : CLASS` per entry.

```mlk
pub data Color = Red | Green | Blue deriving color-eq : Eq, color-ord : Ord, private color-show : Show
```

- A derived impl is an ordinary searched impl (§5.1): the data's type constructor covers its parameters (§5.2),
  its name enters the module, an entry can pass it (§10.1),
  and diagnostics and the IDE use it.
- The class has a single parameter (`Show`, `Eq`, `Ord`, …): the head is that class applied to the data
  (`Eq[Color]`), and the head's variables are the data declaration's (§5.1):
  a derived impl declares no parameters of its own.
- The context is one binder per data parameter (`{show-a : Show[a]}` for `data Box[a]`),
  plus the per-type binders the deriving clause writes:
  `data Person(name : String) deriving eq-person : Eq { eq-string : Eq[String] }`.
  The generated impl is `eq-person{eq-string : Eq[String]} : Eq[Person]`,
  and its body calls `eq{eq-string}(x.name, y.name)`.
  A per-type binder is matched by the field type's normal form and serves every field of that type;
  per-field binders and extensible deriving logic are deferred (§12).
  A field with no matching binder uses search, and a recursive field finds the impl being derived (§7).
- A deriving context binder is a constraint over a field type, not necessarily a subterm of the head;
  the derived impl may carry it because its body is structural.
  A binder over the data type itself is rejected: a recursive field uses the generated impl,
  not a dictionary supplied for the whole type.
  An unused binder is a warning.
- Deriving is restricted to data whose parameters all have kind `Type`.
  A higher-kinded parameter (`data Free[f : Type -> Type, a]`) is not derivable in v1 (§12).
- Visibility is inherited from the data, and an entry may lower it with `private`:
  above, `color-eq` and `color-ord` are public with the data, `color-show` is the module's own.
  `pub` raises what a declaration leaves private, `private` lowers what it leaves public,
  and a derive cannot rise above its data (§9).
- The members are generated structurally from the constructors and the fields,
  and checked in the data's module against that module's layers (§7) —
  so a private impl of the module can take part in them.
- The derives of one clause enter the module's table before any of them is checked,
  so `color-ord`'s superclass search sees `color-eq`.
  A derive does not implicitly derive a superclass:
  `deriving color-ord : Ord` needs `Eq[Color]` from the clause or the module.
  If both a class and its superclass are derived and the superclass derive has a per-type binder,
  the subclass derive writes the same binder to use the same dictionary;
  otherwise the superclass search may choose another one.
- A derived impl may omit a defaulted member; the class's `required` set is checked (§8.1).
- Which classes are derivable is the compiler's set; a class cannot declare itself derivable.
  The first version's set contains only classes without associated types:
  "structurally" does not define the equation for an associated type,
  so a class with one cannot be derived.
  For a class without associated types, `private` may lower a derive of a public data,
  and `pub` may not raise a derive of a private one (§9).
  A class with more than one parameter is not derivable in the first version —
  which argument the data type would take is a decision of its own.
- A public derived impl is a commitment: its behavior follows the field types' impls.
  A private one keeps the structural semantics changeable inside the data's module
  and keeps the derived equations out of the interface (§9);
  it does not shadow anything outside that module.
  With no searched blankets (§5.5), a public derive is the ordinary way to provide the impl:
  an explicit universal default is not searched, so it does not compete with the derive.

## 6. Coherence

Two regimes, split by whether a class has associated types.

- **A class with associated types requires strict uniqueness.**
  No two public searched impls for the same class may have unifiable heads.
  A project-wide pass checks this over the impl tables in interfaces;
  it reads only interfaces and is cheap.
  Rationale: the equations of §4 must have exactly one result.
  A sealed non-public impl (§4) is in no interface;
  an overlap with it is an ambiguity at the use, never a silent choice.
- **A class without associated types allows alternates.**
  Several impls may match one goal;
  the choice is made by layer and by explicit passing (§7).
  There are no priorities, no "most specific wins", and no backtracking.
  An ambiguity that no layer and no explicit argument resolves is an error.
  At a use site that can write an entry it is always resolvable, because every impl is named (§5.1);
  a superclass search at an impl declaration has no entry, so its ambiguity is the declaration author's to fix.
  A searched impl covers its parameters (§5.2),
  so no impl matches every goal of its class;
  a generic default is an explicit impl and is passed by name (§5.5).

"Adding a searched impl" is therefore one of two things for code that already compiles:

- a previously failing goal now succeeds (error → success);
- a use site becomes ambiguous (a loud error).

An explicit impl is not searched: adding it changes no resolution;
it adds a name for an entry or an alias (§5.5).
A local or private alias is a layer, so its addition changes resolution only in its module or body.

A candidate that was unusable because its context failed (§7)
becomes usable when the missing impl arrives:
the goal either succeeds (it was the only candidate) or becomes ambiguous (the loud second case).
It never silently re-chooses: a **public** impl affects every module whose closed set contains
its module, and the change is either a success or a loud ambiguity.
Inside the module that declares a **private** impl, or the body that declares a **local** one,
the new impl is a nearer layer and does change resolution — that is the point of the layers.

## 7. How a goal is discharged

A goal is a class applied to arguments: `Ord[Int]`, `Functor[Result[Int, _]]`.
Discharging tries, in this order:

1. **Braced givens** — the lists introduced at the call site, innermost first (§10.1).
2. **Assumptions** — the `{}`-bound dictionaries of the enclosing function or impl (§8.2, §5.3).
   The caller's explicit choice wins over any impl.
3. **Local impls** visible at the use site, one flat layer; no local impl shadows another,
   and two matches in the layer are an ambiguity (§9).
4. **Private impls** of the current module (§9).
5. **The closed set** of public searched impls (§7.2).

The class dictionary of a class-qualified call is the first goal of the call,
and the method's own constraints follow it.

Within a **search layer** (3–5), a candidate is **usable** when its context can be discharged:
one whose context has a goal with no candidate is dropped,
while one whose context is ambiguous or still flexible stays,
so the ambiguity remains loud.
A search layer with matching heads but no usable candidate still counts as matched:
the search does not fall through to an outer layer,
and the error lists the candidates and their failed contexts.
The filter applies to classes without associated types (§6);
with associated types, the equations must stay canonical, so a failed context is an error.
Explicit entries (§10.1) are choices, not candidates:
an entry whose context fails is an error and is never filtered.
An explicit impl (§5.5) is not in any layer; only an entry can name it.

Match quality is about the dictionaries in hand:
a binder or an entry offers the goal it names and the superclass projections of it,
and such a source is matched in two passes — the named goals first,
the projections only when no name takes the goal **from that source**.
More than one match in one pass is an error;
a projection never competes with a name from the same source.
Across sources, the layer order decides:
a projection found in a nearer layer wins over a name found in a farther one.
The search layers (3–5) match heads one-way, as §7.1 says, with no projections.
An impl's own body may discharge a goal by the impl it belongs to:
a recursive field — `show` on the tail of a `Tree[a]` — finds it in the closed set,
and the dictionary is then a recursive value (§10).
Shadowing exists only between layers, never inside one.
Across layers, the first layer with a match decides.
Assumptions are tried before local impls:
the caller's dictionary is the most intentional one,
and the other order would let a local declaration silently override it.

### 7.1 Matching

Matching is one-way and first-order:
the goal is matched against the head, pattern variables bind subterms,
and both sides are compared in normal form (§3.4).
A parameter that occurs more than once binds at its first occurrence,
and every later occurrence is checked against that binding, in normal form.
There is no backtracking and no search inside a failed match.
A candidate whose context fails is a separate question (§7);
the head match itself is not retried.

Matching under a type lambda is first-order and alpha-equivalent:
the lambda's binders are rigid, a pattern variable binds only subterms outside them,
and no pattern variable may be instantiated to a binder.
`fn[t] => Result[t, t]` therefore does not match `fn[u] => Result[u, e]` — no single `e` works —
while `fn[t] => Result[t, e]` matches `fn[t] => Result[t, Int]` with `e = Int`.
A type in normal form is a lambda or a spine, never both:
η-normalization makes `fn[t] => Result[Int, t]` the spine `Result[Int, _]`,
so it matches the err-functor head, not the ok-functor one.
The strict-uniqueness pass (§6) unifies heads under the same rigid-binder rule.

A goal that contains `Error` is treated as discharged,
so one mistake makes one diagnostic ([ADR-0017](../adr/0017-resolved-types.md)).

### 7.2 The closed set

For a goal `C[t1, …, tn]`, the candidate modules are:

- the module of `C`;
- the module of every type constructor occurring in the arguments, at any depth, in normal form.

Builtins and prelude types live in the prelude module, which is included like any other:
`(->)`, `Reader`, `Int`, `String`, and the standard classes all resolve there.
An associated type projection contributes the module of its class,
and the constructors of its arguments, at any depth.

This is [ADR-0004](../adr/0004-module-system.md)'s placement rule read as a computation:
those are exactly the modules that may hold an impl for this goal.
The set is computed from the goal alone, before any table is read,
so a failed search still reads those tables and depends on them (§7.6).

Subgoals of a matched impl's context are discharged recursively, each with its own set.
An explicit impl (§5.5) is in its module's table but is never a candidate of the search;
a failed goal reads it to name it in the diagnostic (§7.4).

Cost: a handful of modules for a typical type, bounded by the size of the goal.
There is never a project-wide scan.

**Impls are not imported.**
A searched public impl is found by type, not by name;
names are imported only to pass an impl explicitly (§10.1).
An explicit impl is never found by type; its name is the only way to pass it (§5.5).
This is a deliberate difference from Haskell (instances arrive through imports, with orphan rules)
and from scope-based givens in other languages:
here the search set is a function of the goal's type,
which is what makes the search closed and cacheable.

### 7.3 Flexible goals and splits

Inside a body a goal may still contain inference variables.
If the head is not known the constraint is deferred;
an unresolved goal at the end of the body is an ambiguity error — there is no defaulting.

The interesting case is a flexible application against a constructor spine.
Worked example: `r->map(f)` with `r : Result[Int, String]`
and `map : fun[F, a, b]{functor-f : Functor[F]}(xs : F[a], f : a -> b) : F[b]`.
The equation is `F[a] = Result[Int, String]` with both `F` and `a` unknown.
There are finitely many _splits_:

- `F = Result[Int, _]` (the constructor applied to its first argument), `a = String` — maps the `err` parameter;
- `F = fn[t] => Result[t, String]`, `a = Int` — maps the `ok` parameter.

The rule:

1. enumerate the finitely many splits of the equation;
2. keep those consistent with every other equation at the site —
   a known expected type usually leaves exactly one;
3. if more than one remains, keep those whose goal (`Functor[F]`) has a usable impl
   in its closed set, counting only impls that tell the candidates apart —
   one that is usable for exactly one candidate settles the others;
   an impl whose context succeeds for one split and fails for another does discriminate;
   only the closed set is consulted here, and braced givens, assumptions,
   and local or private impls do not guide a split;
4. exactly one survivor decides;
   more than one is an ambiguity error that lists the survivors,
   and zero is a no-impl error that lists the splits and why each was excluded.

A searched impl covers its parameters (§5.2),
so step 3 is decided by a head that names a constructor or a type lambda;
an explicit universal impl is not searched and does not take part.
A split is not enumerated for a class with associated types:
different splits would give its associated type different normal forms,
and the equations must stay canonical.
The caller names the dictionary or writes the instantiation.

A caller can choose the split instead of letting the rule find it:
naming the dictionary — `r->map{functor-result-ok}(f)` —
instantiates `F` from the impl's head (§10.1) and leaves nothing to step 3;
it is also what an ambiguity in step 3 asks for.
Writing the instantiation is the other way —
`r->map[fn[t] => Result[t, ?]](f)`, or with the whole type when it is known —
and the `?` is solved by the same equation (§3.6).

Step 3 is the only place where impl tables influence type inference.
It is deliberately last, the candidate set is finite and small,
and it is loud: adding the second usable impl turns every previously unannotated site into an error,
never into a silent re-choice.

Step 3 reads the impl tables of the constructors occurring in the candidate splits,
which are exactly the constructors of the equation's type,
and the context classes of the impls it filters,
which are already keyed as failed searches (§7.6);
so the invalidation argument of §7.6 holds for the deferred case too.

### 7.4 Failure and diagnostics

A goal that cannot be discharged is an error that reports:

- the goal and its normal form;
- the braced lists and the layers tried, with the impls that matched in each,
  and which of them were usable (§7);
- the subgoal that made each dropped candidate unusable;
- a non-public impl of the current module that would have matched the goal (§9);
  a non-public impl of another module is in no interface the search reads, so it is never listed;
- an explicit impl that would have matched the goal, with the entry that would pass it (§5.5);
- for a flexible goal, the candidate splits and why each survivor was excluded;
- an entry that was never used, and the list it sits in.

The error is data, not text; rendering belongs to the host ([ADR-0009](../adr/0009-pass-contract.md)).

### 7.5 Resolution and checking

Discharging a goal happens while a body is checked, against the body's own surface.
It never needs the result of checking another body ([ADR-0017](../adr/0017-resolved-types.md));
a public function's constraints are written, so a body is checked with them known.

### 7.6 Incrementality

The input of a body's check includes the impl tables of every closed set the body computed —
including the sets where the search found nothing:

- adding an impl to a module M invalidates the bodies whose closed set contains M —
  including the bodies that searched M's table and found nothing there —
  because the driver keys those reads like any other input ([ADR-0008](../adr/0008-compiler-driver.md));
- a `no impl` error disappears exactly when the impl that fixes it appears;
- a candidate dropped by context filtering is a failed search of its context:
  the body's key includes the class and modules of that subgoal,
  so the impl that makes the context hold re-checks the body —
  and the goal either succeeds or becomes an ambiguity, never a different success (§6);
- an explicit impl is read only when an entry names it;
  a failed goal also reads the table of its module to list it in the diagnostic (§7.4),
  which is the same key;
- nothing depends on the _non-existence_ of an impl as an unkeyed global fact:
  the dependency is on the tables that were read,
  and those are determined statically by the goal (§7.2).

That is the property [ADR-0004](../adr/0004-module-system.md) requires,
and the split rule of §7.3 preserves it:
candidate splits come from the equation,
and the equation's constructors come from the goal's normal form.

## 8. Classes and impls in the surface

### 8.1 Class declaration

```mlk
pub class Index[Collection, Key] =
    type Output
    fun get(collection : Collection, key : Key) : Output
end

pub class Container[c] =
    type Element
    type Mapped[t]
    fun map[t](xs : c, f : Element -> t) : Mapped[t]
end
```

- The body is opened by `=`, ended by `end`;
  the members are `type`, `fun`, and `required` declarations.
- A `fun` declaration carries no `end` of its own.
- A `fun` may carry a body: it is the member's **default** (below).
  A `fun` without a body is required.
- A `required` declaration names the `fun` members an impl must provide;
  a `type` member is always part of the impl.
- A class is a namespace: `Index::get`, `Index::Output`.
  The module imports what it needs: `use std::classes::Index::{self, get}`.
- There are no methods as a language mechanism:
  `list->get(0)` is `get(list, 0)` ([ADR-0012](../adr/0012-split-the-dot-operator.md)).
  A dictionary name is a namespace, not a value: `d::m(x)` is `C::m{d}(x)` (§10.1).
  It is a qualified call, not a method on a runtime value and not a first-class dictionary.
  A call that writes no dictionary, `C::m(x)`, leaves the dictionary of `C` to search.
- A class is neither a type nor a value:
  constraints are their own syntactic layer (the `{}` block of a function or an impl),
  there is no `Constraint` kind, and no class as a parameter of a class in the first version.

Superclasses:

```mlk
pub class Ord[a] : Eq[a] =
    fun compare(x : a, y : a): Ordering
end
```

`Ord[a]` entails `Eq[a]`:
a dictionary of `Ord[a]` embeds one of `Eq[a]`,
and the methods of a superclass resolve under the subclass's constraint.
A class may name several superclasses: `class C[a] : A[a], B[a]`.
Each contributes a dictionary field, in declaration order, and each is searched at the impl's declaration.
A superclass constraint may be any class application over the class's parameters and types built from them
(`: Foo[List[a]]`), not only a bare parameter.
A cycle in the superclass graph, or a class naming itself, is a static error.
A superclass with associated types is **named through its own projection**:
the subclass does not redeclare the type and does not equate two names.
The projection carries the superclass's actual arguments:

```mlk
pub class Collection[c] : Iterator[c] =
    fun get(collection : c, index : Int) : Iterator::Item[c]
end

pub class IndexedCollection[c, k] : Index[c, k] =
    fun get(collection : c, key : k) : Index::Output[c, k]
end

pub impl iterator-list[a] : Iterator[List[a]] =
    type Item = a
    fun next(xs : List[a]) : Option[a] = ...
end

pub impl collection-list[a] : Collection[List[a]] =
    fun get(xs : List[a], i : Int) : a = xs->List::nth(i)
end
```

There is no `Self` to project through: a class is multi-parameter,
and a superclass may be over a composed type (`class C[a] : Foo[List[a]]`),
so the superclass's implementing argument is not a single self type.
The projection names the superclass and every argument — `Index::Output[c, k]`,
`Foo::Item[List[a]]` — and that is the only form.
The impl of the subclass does not provide the superclass's associated type;
the superclass impl does, and its class has strict uniqueness (§6),
so the projection has one value for a concrete type.

A class may expose the name under its own namespace with a **type alias**:

```mlk
pub class CollectionNamed[c, k] : Index[c, k] =
    type Output = Index::Output[c, k]
    fun get(collection : c, key : k) : Output
end
```

`type Output = ...` in a class body is a transparent alias, not an associated type
and not a default: the impl does not provide it, it carries no dictionary field,
and `CollectionNamed::Output[c, k]` reduces to `Index::Output[c, k]`.
It is how the name is directly available in the class's namespace; without it, the projection is the name.
An associated type declaration is `type Output` with no right side, and its equation is the impl's (§4).
A class that declares its own associated type with a superclass's name declares a different type:
the projection still names the superclass's.
An alias may take own binders (`type Step[t] = Iterator::Step[c, t]`);
it is then a transparent type-level function, and the impl still does not provide it.

#### Default methods

A `fun` member may carry a body; the body is the class's **default**.
An impl may omit a defaulted member, and its dictionary field is the class's default.

```mlk
pub class Eq[a] =
    required (eq | neq)
    fun eq(x : a, y : a) : Bool = not(neq(x, y))
    fun neq(x : a, y : a) : Bool = not(eq(x, y))
end
```

```mlk
pub impl eq-int : Eq[Int] =
    fun eq(x : Int, y : Int) : Bool = int-eq(x, y)
end
```

- The default body is checked at the class declaration,
  with the class's parameters abstract, its superclass constraints in force,
  and its associated types abstract.
  The impl's equations reduce the associated types where the default is used (§4).
  The default body is compiled once, like any other body (§10).
- A default may call another member of the class — including one the impl overrides.
  The call goes through the dictionary field, so the dictionary is a knot (§10):
  `neq` above calls the impl's `eq`, not a copy of the default `eq`.
  The same holds inside an impl's member body: the class's member names are in scope
  and denote the member applied to the dictionary being built; `Eq::neq` is the qualified form.
  An impl's `fun` member carries a body; a member without a body is a class declaration,
  not an impl one.
- Every member without a body is required.
  The `required` declaration is a formula over the members with bodies;
  it states which of them an impl must still provide when the defaults are mutually recursive:
  `required (eq | neq)` means "at least one of `eq`, `neq`".
  `,` (conjunction) binds tighter than `|` (disjunction), as in Haskell's `MINIMAL`;
  the parentheses group the formula.
  A member without a body is always required, and naming it in `required` is redundant:
  the compiler reports a warning, not an error.
  Without a `required` declaration no defaulted member is required.
  This is Haskell's `MINIMAL`; a member with a body is the Rust-style default.
- The `required` declaration is lexical and is part of the class's signature.
  The compiler never infers it from the default bodies or from their dependency graph.
  Changing a default body therefore does not change which impls are valid;
  only a change to the `required` declaration does (§7.6).
  An inferred set would make the validity of impls in other modules
  depend on the bodies in this class.
- A missing required member is an error at the impl;
  a default body that does not match its member is an error at the class declaration.
- The class's interface records which members have a default and the `required` formula;
  an impl that omits a member depends on that fact, not on the default body.
  Changing the default body re-checks the class, not the impls (§7.6).
- Default methods are dictionary construction, not search:
  they do not affect which impl is chosen, and adding one to a class
  cannot make an existing use ambiguous (§6, §7).
- The default body may use the superclass dictionaries of the class;
  the impl's context supplies them, as for any other member (§5.3).
- A derived impl may omit a defaulted member; the class's `required` formula is checked (§5.6).
- A default with an extra context or a more specific type — Haskell's `DefaultSignatures` —
  is a separate extension and is deferred (§12).
  The Rust-style default and the `required` declaration are in the first version.

### 8.2 Constrained functions

```mlk
fun sort[a]{ord-a : Ord[a]}(xs : List[a]) : List[a] = ...
```

The constraints are a `{}` block between the type parameters and the value parameters.
An entry is a named binder (`ord-a : Ord[a]`) or an associated-type equation
(`Iterator::Item[i] = a`, §4).
A call writes an entry for each binder it chooses, comma-separated:
`describe{show-int, eq-int}(1)` fills them in order, and
`describe{eq-a = eq-int, show-a = show-int}(1)` names them.
A named entry is `binder = dictionary-expression`.
A binder is filled at most once, and an omitted binder is inferred by search (§7).
An equation adds no entry: it constrains the binder whose type is its subject.
The declaration reads like the call (`sort[Int]{ord-int}(xs)`):
`[]` types, `{}` dictionaries, `()` values, in that order at both ends (§10.1, §13).
The name is what explicit passing refers to inside the body (§10.1),
and what a printed derivation labels this dictionary with.
The binder also names the class's members: `iter::next(it)` is `next{iter}(it)`.
The qualifier is the dictionary, not the value; `next` resolves in the class's namespace (§10.1).
The dictionary itself may be left to search: `Iterator::next(it)` with no `{}` entry searches
`Iterator[i]` by the levels of §7, the same way `sort(xs)` searches `Ord[List[a]]`.

Constraints are not types and do not appear in the type of `sort`;
they are discharged at every call site of `sort` (§7).
A constrained function is not a value: only a call discharges its constraints.
A value is written as `fn(xs) => sort(xs)`, whose body is a call site;
capturing the dictionary at value creation is deferred (§12).
Constraint binders live in their own namespace: a binder is not a value and not a type,
and only an entry names it (§10.1).

An argument may hide its type behind `impl`:
`fun consume(iter : impl Iterator) : ...` is
`fun consume[i]{iter : Iterator[i]}(iter : i) : ...`.
The argument is universal like any other, not existential: the caller picks the type.
The bound takes its name and its location from the parameter,
so the body can pass it on (`next{iter}(it)`) and a printed derivation can write it,
and it comes after the written binders, in parameter order (§10).
An `impl` argument carries no associated-type ascription: its hidden type has no name
for the left side of the separate equation (§4), so an ascription is written in the named form —
`fun first[a, i]{iter : Iterator[i], Iterator::Item[i] = a}(it : i) : Option[a]` —
and the `impl` sugar is for a bound without one.
A parameter carrying `impl` is named, carries one class, and `impl` stands at the top of its type;
a second class, a nested `impl`, or a wildcard parameter is written in the named form.
One class per `impl` parameter: `x : impl Eq`.
Several bounds in argument position use the named form (`{eq-x : Eq[a], ord-x : Ord[a]}`);
the result position may write `impl Eq + Ord`, because the package carries the dictionaries
and no lexical binder is needed.
The hidden type's kind is the kind of the class's first parameter, and its position is after
the written type parameters; the hidden dictionary binder is after the written constraints,
in parameter order.
The class's first parameter is the implementing type; `impl Index[Int]`
hides the collection of `Index[Collection, Key]` and fixes `Key = Int` (§10.2).

### 8.3 Pattern matching, for reference

```mlk
match xs with
| Nil => 0
| Cons(x, rest) => x
end
```

A `match` is ended by `end`.

## 9. Local and private impls

```mlk
fun leaderboard(people: List[Person]): List[Person] =
    local impl by-score : Ord[Person] =
        fun compare(x : Person, y : Person) : Ordering =
            compare(x.score, y.score)
    end in
    people->sort()
```

A local impl with a class that has associated types uses a local `data` in the same block:

```mlk
fun parse-and-index(input : String) : ... =
    local
        data Box = Box(String)
        impl index-box : Index[Box, Int] =
            type Output = String
            fun get(b : Box, i : Int) : String = ...
        end
    in
    ...
```

- A local impl is a declaration with `local … in`, like `local fun`.
  It is visible in the expression after its `in` and in the items written next to it,
  not to the end of the enclosing body: a `local` is an expression,
  and its scope is its items and its `in` expression.
  The single-item form `local impl … end in` is the same block with one item.
- The context namespace of a body is lexical, like a value's:
  a `local` block introduces a scope — its items and its `in` expression —
  and a declaration is visible in that scope and in the scopes nested in it.
  Shadowing is forbidden: a declaration may not reuse a name that is visible at its position —
  a local impl in a nested `local` may not shadow an outer local impl or a constraint binder —
  and a duplicate in one block is an error.
  Two sibling `local` blocks may each declare the same name, because neither is visible in the other.
  A local impl may share a name with a module impl; the module impl remains path-nameable.
- It is nearer than the private and public search layers in its scope —
  its block's items and its `in` expression —
  but not than the caller's assumptions, which §7 tries first;
  it is passable by name like any impl.
- A local impl of a class with associated types needs a head sealed to the body —
  a nominal local `data` declared in the same `local` block (§4).
  The head's variables are the impl's own parameters; a local impl does not capture
  a type parameter of the enclosing function.
  A type parameter is not a sealed head:
  at a call it can be instantiated to a public type whose public impl has a different equation.
  A module-private type is visible elsewhere in the module and is not sealed to the body;
  a local impl for it is a private impl, not a local one.
  This is why local associated-type impls are available only with local data.
- A local impl's superclass search is a goal discharge in its body:
  it uses the body's layers — assumptions, local impls, private impls, and the closed set —
  in the order of §7.
- A private impl is a plain `impl` without `pub`: module-visible,
  a participant in the search of this module's bodies only,
  and a shadow of public searched impls of the same class for this module
  (`pub impl` is the public spelling; a non-public impl of a class with associated types needs a sealed head, §4).
- An impl whose right-hand side is an entry instead of a member list is an **alias** (§5.1):
  `impl by-name : Ord[Person] = people::ord-person-by-name`.
  It declares one dictionary, not a list of members, so it carries no `end`;
  the entry gives the target and its type arguments and context entries (§10.1).
- An alias of a searched target must be **nearer** than the target:
  a local alias may target any impl; a private alias may target a public impl;
  a private alias of a private impl in the same module is a duplicate and is rejected.
  A `pub` alias of a searched impl would add a second candidate for its head
  and is not allowed.
  A `pub` alias of an explicit impl is allowed: the target is not searched,
  so the alias is a searched dictionary for its head (§5.5);
  its head must obey the covering rule (§5.2), and if another searched impl matches,
  the usual ambiguity rule applies.
- An alias adds no equations, so it needs no sealed head even for a class with associated types (§4):
  the equations are the target's, and the target is already visible where the alias is.
  An alias may not be more visible than its target: a public alias of a private impl is an error.
  An alias's entry is resolved at the alias's declaration, not at each use:
  the alias declares one dictionary, and its context is searched with the declaration's module layers.
  This is what keeps an alias a stable entity for incrementality and local reasoning.
  This is the one-line module-scoped opt-in to an explicit universal default
  or the module's choice among public alternates.
- Closures may capture the dictionary a local or private impl resolves to,
  like any value ([ADR-0026](../adr/0026-closure-representation.md)).
- A diagnostic says which layer won: "`by-score` (local, line …) was chosen".
  For an alias, it also names the target.

The local form is the same equation:
`local impl by-name : Ord[Person] = people::ord-person-by-name in body`.

Local impls are the design's answer to the ergonomics that Modular Implicits get from open scoping:
an override is lexical, explicit, named, and bounded;
the alias is its one-line form.

## 10. Dictionaries and code

- A class compiles to a **dictionary**: a record whose fields are the methods
  as function values, plus a field per superclass dictionary.
- An impl compiles to a dictionary value;
  an impl with a context compiles to a dictionary **constructor**:
  a function from the context's dictionaries to this dictionary.
  Its superclass fields come from the impls chosen where it is declared (§5.3).
- A function with constraints takes one hidden dictionary parameter per constraint,
  in the order the binders are written in its `{}` block,
  then the `impl` arguments in parameter order (§8.2).
  Each call discharges its goals to dictionary expressions:
  an assumption, a global impl value, a constructor application, or an explicit argument (§10.1).
- There is no runtime search: every dictionary is a value built statically.
  A dictionary may be recursive: the members of an impl may use the impl itself (§7),
  and its value is built as a knot.
  Recursion is allowed only through a member function:
  the dictionary constructor's context may not name the impl being declared,
  directly or through an alias, unless the cycle passes through a function value.
  `impl foo : Foo[Int] = explicit-foo[Int]{foo}` is an unguarded cycle and is rejected.
- A defaulted member is the class's default function applied to the dictionary being built;
  an impl's override replaces the field.
  The dictionary is a knot (§7), so a default that calls another member sees the override.
- A dictionary is a heap record — a word like any value ([ADR-0018](../adr/0018-values-as-words.md)).
- There is no monomorphization:
  a generic function is compiled once and dictionaries flow as values;
  specialization is an optimizer concern (§10.3).

### 10.1 Explicit passing

```mlk
people->sort()                               // the layers decide
people->sort{ord-person-by-name}()           // a flat entry: a given for this call
sort{ord-int}(xs)
compare{ord-list{ord-by-magnitude}}(xs, ys)  // an applied entry: the path, written down
compare{ord-a}(x, y)                         // a binding of the enclosing body
```

A call writes its slots in the order the declaration binds them:
type arguments in `[]`, dictionaries in `{}`, values in `()` —
the same three lists in the same order at both ends (§8.2).
A braced list after a callee, before the argument list, is a comma-separated list of _dictionary expressions_.
They are not terms: an entry stands only there,
and a dictionary cannot be bound, passed, or stored as a value.
A `{}` list is positional or named:
`{show-int, eq-int}` fills the binders in declaration order,
and `{eq-a = eq-int}` fills the binder `eq-a`.
A binder is filled at most once; an omitted binder is inferred by search (§7),
so `describe{eq-a = eq-int}(1)` leaves `show-a` to search.
A named entry names a binder of the callee, not a class member.
An entry is `name[type-arguments]{entries}`; its head is one of two names:

- an impl, which the entry passes as the dictionary it is;
- a constraint binder of an enclosing body (§8.2, §5.3),
  which the entry passes as the dictionary that binder holds.

An explicit impl (§5.5) is an impl, so the first case covers it:
the entry's type arguments instantiate its free parameters,
and its context is the entry's braces, or the search at the use when they are left open.
It is never a search candidate, so an entry is the only way to use it directly.
The braces of an entry follow the same rule: positional or named, the same binder names.
The type author's alias (§5.5) is the usual way to make it available to search.
An entry is also the right-hand side of an impl alias (§9):
`impl by-name : Ord[Person] = people::ord-person-by-name` builds the module's dictionary from the named impl.
A dictionary name qualifies a member:
`d::m[Ts]{own}(args)` is `C::m[Ts]{d, own}(args)`, where `C` is the dictionary's class;
for a superclass member, `C` is that superclass and `d` is its projection from the dictionary.
`d` is a constraint binder or a bare impl name whose head fixes its parameters, not a value;
an explicit universal impl with free parameters uses the entry form.
`m` is a `fun` member of `C` or of a direct superclass, and more than one match is an ambiguity.
The member's own `[Ts]{own}` are the usual slots; the class dictionary is the first goal.
A call may write it as its first entry, or leave it to search:
`C::m[Ts](args)` searches for the dictionary of `C` by the levels of §7,
and `C::m[Ts]{d, own}(args)` writes `d` first.
`d::m` is a call: `fn(x) => d::m(x)` is the value form, and `d::m` alone is not a value.

An entry offers the goal of its head and the superclass projections of it,
matched as §7 says: a name takes the goal first, a projection second.
A binding entry lets a whole path be written without repeating a constraint:
in a body with `{ord-a : Ord[a]}`, `xs->sort{ord-list{ord-a}}()` builds `Ord[List[a]]`
from `ord-list` over the caller's own `ord-a`.

The lists are lexical layers of resolution — the first step of §7:

- Discharging a goal walks the enclosing lists innermost-outward,
  then the assumptions, then the layers (§7);
  within one list a goal must match at most one entry in a pass, and more is an ambiguity error.
- A **flat entry** (`ord-by-magnitude`) is a given for the whole subtree below its list:
  with `pub impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]]` and two `Ord[Person]` alternates,
  `compare{ord-by-magnitude}(xs, ys)` fixes the element order
  while the outer `Ord[List[Person]]` still comes from search.
- An **applied entry** (`ord-list{ord-by-magnitude}`) is a given too,
  and its braces are the innermost list for the goals of its context.
  A gap falls through to the enclosing lists and to search,
  and that is deliberate: generic code needs the fall-through,
  so a closed braced subtree as an enforced mode is not expressible (§12).
  A tree is kept closed by completeness instead:
  every entry head is a name — an impl for constructor-headed goals,
  a binding for parameter goals — so a resolved derivation can be written,
  printed, and pasted back whole (§8.2).
  The one source that is not an entry is an opaque value's package:
  its dictionary is the value's own, so a printed derivation marks it as the value's witness
  rather than as a name (§10.2).
- Every entry must be used at least once; an unused one is an error.

What the applied form is for:
every choice of a resolution path can be written down,
one goal at several depths can take different dictionaries,
and a chosen resolution prints in this language —
so an IDE can offer "make this explicit", and a test can freeze a derivation.

- Type arguments on an entry are a prefix of the impl's parameters:
  `ord-list[Int]` pins the first, and the rest are inferred from the goal.
  In the common case they are redundant — the goal fixes the parameters;
  they earn their place when the goal still has a flexible one.
  The call itself has a type slot in front of the `{}` list —
  `compare-lists[Int]{ord-int}(xs, ys)` — and what is written there is a prefix
  of the callee's parameters as well; the omitted ones are inferred,
  and a `?` stands for a slot left open before a written one (§3.6).
  A split is written by naming its dictionary (§7.3) —
  or by writing the instantiation itself, with `?` for the part that is not pinned (§3.6).
- An entry may determine remaining type arguments from its own head
  (passing `{ord-int}` where `Ord[a]` is wanted fixes `a = Int`):
  explicit, so it is allowed, unlike the implicit step 3 of §7.3.
- A name resolves like any name, imports included: `use std::core::ord-int`.
  A binder or a local impl of an enclosing body is nearer than any module entity of the same name,
  and wins; a module impl remains nameable by a path.
  A binder and a local impl share the body's lexical context namespace, which forbids shadowing:
  a declaration may not reuse a name visible at its position (§9).
- Braces do not collide with anything in expressions:
  records are written with their constructor (`Record(x = 1)`),
  and rows and effects, when they arrive, are type-level syntax.

Deferred: effect handlers may later want the same call-site postfix.
If they do, the resolution must be by what the callee demands
(an instance vs a handler), never by a name-lookup order (§12) —
and the declaration's `{}` slot is where that demand is written.

### 10.2 Opaque result types

```mlk
fun make() : impl Iterator[Item = Int] = ...
fun both() : impl Eq + Ord = ...
```

- `impl BOUNDS` in result position declares a fresh **opaque type** `O`
  with the bounds and associated-type ascriptions written there.
  Several bounds are written `impl Eq + Ord`;
  an `impl` stands at the top level of the result type, and each occurrence is its own opaque type.
  A nested occurrence such as `List[impl Show]` is deferred (§12):
  the container would need a dictionary witness that the value does not carry.
  The hidden type is the class's first parameter;
  the written arguments are the remaining parameters, and an associated type ascription is written by name.
  The ascription is inline in the bound because the opaque type `O` has no name before it;
  a named constraint writes a separate equation instead (§4).
  For a multi-parameter class the remaining arguments and the ascription share the `[]` list
  (`impl Index[Int, Output = String]`); naming the opaque type is the deferred fix (§12).
  `impl Index[Int]` for `class Index[Collection, Key]` hides the collection and fixes `Key = Int`;
  `impl Encode[Json]` hides the encoded type and fixes the format.
  A class whose implementing type is not its first parameter cannot be written in this form.
  An `impl` in a class member's result, a type alias, or a data field is not a function result
  and is rejected; the named form or a data wrapper is used.
  This is Rust's `impl Trait`, spelled with the same keyword as an impl declaration.
  An `impl` in an _argument_ is the opposite — a universal parameter, not an opaque type (§8.2).
- The interface of the module contains exactly what the signature says:
  `O`, its bounds, and its ascriptions.
  It does **not** contain the hidden type:
  the interface pass reads signatures and never bodies,
  and with the uniform word representation there is no layout reason to export the hidden type.
  (A monomorphizing compiler would need it in the interface for layout; this one does not.)
- The hidden type is unnameable in source, its own module included;
  no impls can be written for `O`, and its only methods are those of its bounds.
  A caller cannot build the bound dictionaries statically, so the value carries them:
  a value of an opaque type is a **package** — a heap record holding the word
  and one dictionary per bound, superclasses riding inside them;
  the package is one word ([ADR-0018](../adr/0018-values-as-words.md)).
  A method call on it reads the dictionary from the package;
  passing it to a constrained function passes that dictionary as the hidden argument.
  With several bounds, a superclass goal is matched by the named bound first
  and by the superclass projection second (§7):
  `impl Eq + Ord` uses the written `Eq` for an `Eq` goal,
  and `Ord`'s own `Eq` field for the methods of `Ord`.
- The defining module checks conformance where the body is:
  the returned type must be an instance of the bounds,
  and every ascription must hold after reduction.
- `impl Iterator[Item = Int]` pins the associated type for callers;
  without the ascription `Iterator::Item[O]` stays a stuck, opaque form — usable, not reducible.
- Changing the hidden type is a body change:
  nothing about it is in the interface, so no other module is invalidated for checking;
  an optimizer that joins bodies may still see it (§10.3).

### 10.3 Optimization: devirtualization and specialization

Specialization has two meanings, and the design treats them apart.

- **Language-level specialization** — overlapping impls where a more specific head wins (Rust's).
  It is rejected, for the same reason alternates carry no priorities (§6):
  adding an impl would silently re-choose for code that already compiles.
  A program that wants a specific dictionary at one site passes it with `{}` (§10.1);
  one that wants another interpretation for a type wraps the type (§4);
  one that wants a generic default opts in with an alias (§5.5, §9).
- **Code-level specialization** — an optimizer cloning or devirtualizing code — needs nothing from the language,
  and the design already records what it needs:
  every discharged goal in a `CheckedBody` names its chosen source —
  an impl, a constraint binder, an entry, a superclass projection, or a package —
  and every dictionary is a value built statically (§10).
  So a call through a dictionary can become a direct call,
  a method can be inlined, and a hot generic function can be cloned for the instantiation that matters.
- The hidden type of an `impl Trait` result is visible to an optimizer that joins bodies:
  thin-LTO ([ADR-0005](../adr/0005-compiler-pipeline.md)) sees the producer's body,
  so package dictionary access can be devirtualized at the boundaries the join covers.
  Without a join the package stays dynamic; that is the price of opacity.
- Specialization never feeds back into resolution:
  what compiles is decided by the source and the interfaces alone,
  and no optimization decision moves a checking key.

## 11. Open questions

The sections above decide the first version's shape.
This section lists the remaining implementation details and the ADR work.

### 11.1 Remaining implementation details

- **Split edge cases.** §7.3 fixes the constructor-spine case and forbids splits for classes with
  associated types. Flexible-vs-flexible equations and a lambda on the right-hand side still need
  a rule: defer them, and report an ambiguity at the end of the body.
- **Constraint ascription grammar.** The `{}` block is a list of binders and equations:
  `name : Class[args]` and `Projection[args] = Type`, comma-separated.
  An equation's subject is the projection's class application, which must be the type
  of a binder in the same block; the right side is a type over the signature's parameters.
  An equation for an associated type with own binders is written at the function level,
  with a trailing slot: `Container::Mapped[c, _] = fn[t] => List[t]`.
  The equation is a given and is checked after the impl is selected (§4).
  An `impl` argument carries no ascription — its hidden type has no name for the left side —
  so an ascription uses the named form; a result bound keeps the inline ascription,
  because the opaque type is introduced there and has no name before the bound (§8.2, §10.2).
  A per-type binder in a deriving clause is an unrelated `Name : Type` production.
- **Named entries.** A `{}` list at a call or an entry is positional or named:
  `name = entry` fills the binder `name`, a positional entry fills the next unfilled binder,
  a binder is filled at most once, and an omitted binder is inferred by search.
  The name resolves in the callee's binder scope; an unknown or duplicate name is an error.
- **Dictionary namespaces.** A dictionary name `d` may qualify a call:
  `d::m[Ts]{own}(args)` is `C::m[Ts]{d, own}(args)`, with the superclass projection for a
  superclass member. `d` is a constraint binder or a bare impl name whose head fixes its
  parameters, not a value; an explicit universal impl with free parameters uses the entry form.
  `m` resolves in the class's namespace, then its direct superclasses; two matches are an
  ambiguity, and the class-qualified form disambiguates. The form is a call: `d::m` alone is
  rejected unless the capture of §12 is added.
- **Class aliases.** A class-body `type Name[own] = Ty` with a right side is a transparent alias,
  not an associated type and not a default; an impl never provides it.
  It may take own binders (`type Step[t] = Iterator::Step[c, t]`), giving a type-level function.
  The grammar adds the class alias production; there is no `Self` type.
- **Superclass associated-type canonicality.** The superclass's associated type is determined
  by its own impl, whose class has strict uniqueness (§6); the subclass's projection needs
  no equation and no check (§8.1). Tying a superclass's associated type to a class parameter
  by an equation is deferred (§12).
- **Deriving context binders.** A per-type binder is matched by a field type's normal form;
  it is a constraint over a field type, so §5.3's subterm rule needs the derived-impl exception.
  A binder over the data type itself is rejected; an unused binder warns.
- **Kind syntax.** Parentheses for `(Type -> Type) -> Type`; the binder list is in §3.1.
  An associated type's own binder defaults to `Type`; `type F[a : Type -> Type]` annotates it (§4).
- **Interface schema.** The interface separates searched and explicit impl tables;
  the class interface records the default function's entity;
  dictionary fields are ordered superclasses first, then members in declaration order
  (the alternative is the reverse); candidate order is sorted by module path and entity id.
- **Local data.** v1 supports local `data`; a local impl with associated types uses it (§9).
  The ADT document must specify local data.
- **`?` migration.** The grammar, the fixtures, and every current `_` type annotation change.
- **The `CheckedBody` source.** The enum is `Impl`, `Binder`, `Entry`, `Projection`, `Package`;
  the printer and the optimizer consume it.

### 11.2 ADRs and the second document

- **ADR impact.**
  ADR-0004's placement rule is compatible;
  ADR-0016 gains the class and impl tables;
  ADR-0017 gains the variants of §3.4 while keeping the self-contained invariant;
  ADR-0018 gains dictionaries and packages;
  ADR-0026 gains captured dictionaries;
  ADR-0011 gains the prelude classes and `Reader`;
  ADR-0005, ADR-0008, and ADR-0009 gain the passes and keys of §5.3, §7.6, and §10.
  The ADR plan should name, for each, whether it is extended, amended, or superseded.
- **GATs and GADTs.**
  The safe higher-kinded associated type and the flat GAT surface are in v1 (§4);
  §12 defers several equations, recursion, and type families.
  GADTs are a different feature and are deferred.
- **The ADT document.**
  It must answer: data syntax, parameters and kinds, constructors and fields,
  named fields and field access, visibility, recursion, `match` and `end`,
  type aliases, local data, `TypeVarId` for derived impls, deriving semantics,
  and the prelude's data types. The class document depends on all of them.

## 12. Deferred features

- **Searched blankets / universal defaults.** A searched impl whose head leaves a parameter free,
  so a type gets a dictionary without an explicit opt-in.
  Two candidate semantics: a last tier after the closed set (an anchored impl wins, and adding one
  changes the chosen dictionary silently) or a generic given imported by the module
  (the search depends on the import graph).
  Both give up a property this version keeps (§6, §7.2);
  the v1 mechanism is the explicit universal impl and the one-line alias (§5.5, §9).
- **Kind polymorphism**: kinds with variables, `data Compose[f : k2 -> k1, …]`,
  `Fix` over binary constructors, proxy patterns.
  Adding it changes kind checking from equality to matching;
  it is additive to the design (declarations annotate kinds either way),
  but it ends "kinds are ground" and is therefore its own decision.
- Functional dependencies and injectivity of associated types.
- **Type families and the rest of GATs.** The safe subset is in v1 (§4):
  a higher-kinded associated type with a lambda equation, and the surface `type F[a]`,
  applied flat (`C::F[c, t]`), with one equation per impl and no recursion.
  Several equations, overlapping equations, and recursion are a separate design.
- **Named opaque result types.** A result bound's ascription shares the `[]` list with the
  remaining class arguments (`impl Index[Int, Output = String]`); naming the opaque type
  (`impl Index[Int] as O`) would let the ascription be a separate equation, and is deferred.
- **Superclass associated-type equality.** Tying a class parameter or the class's own associated
  type to a superclass's associated type by an equation — the old superclass-head `Item = item`
  form — is deferred; the projection or a class alias names the superclass's type instead (§8.1).
- **GADTs**: constructors with return types, existential fields,
  local equalities introduced by pattern matching, refinement, and coverage.
  GADTs are different from GATs; they are a separate feature and not in the first version.
- **Extensible deriving and per-field binders.** Deriving-specific logic and a binder per field name;
  the first version has per-type binders only (§5.6).
- **Deriving for higher-kinded data parameters.** `data Free[f : Type -> Type, a]` and a
  `Show1`-style class; the first version restricts deriving to Type-kinded parameters (§5.6).
- **Nested opaque types.** `List[impl Show]` and an `impl` under a data type:
  the container would need a dictionary witness at its representation;
  the first version allows `impl` only at the top level of a result type (§10.2).
- **Capturing dictionaries for constrained function values.** `let f = sort` with an expected type;
  the first version allows only saturated calls (§8.2).
- Standalone type families (equations outside classes).
- **Parameterized modules (functors).** A standalone `module` (or a bundle) with type and
  dictionary parameters, applied in a `use` path (`use M[Ts]{Ds}::item`) and scoped with
  `local use`: the three-list symmetry gives compile-time DI, and the v1 dictionary namespaces
  (`d::m`) and named `{}` entries (§10.1) make its body and application read naturally.
  Open before v2: path-independent bundle vs generative functor (the identity of items declared
  inside), dictionaries as lexical givens vs captured values, the declaration kind
  (`module` vs `explicit impl`), and the `use` path's two brace groups.
- Overlapping impls with priorities; type defaulting.
- `DefaultSignatures`: a default method with an extra context or a more specific type;
  the Rust-style default and the lexical `required` set (Haskell's `MINIMAL`) are in §8.1.
- Effect handlers, as implicit arguments and in their syntax:
  braces are taken for dictionaries at a call and at a declaration (§10.1, §8.2),
  so a handler wanting the call-site postfix must be told apart by what the callee demands,
  and that demand is written in the declaration's `{}` slot;
  the syntax is decided when effects are designed.
- Dynamic dispatch.
- Closed braced subtrees (explicit-only resolution) as an enforced mode (§10.1).
- Whole-program monomorphization; code-level specialization is not a language feature (§10.3).

## 13. Syntax reference

```mlk
// Visibility: a plain item is module-private; `pub` raises it ([ADR-0004](../adr/0004-module-system.md)).
// The prelude's classes, data types, aliases, and impls are public; the examples mark them.
// kinds: omitted means Type; an annotation is `Name : Kind` (§3.1)
pub data Result[ok, err]
pub class Functor[F : Type -> Type] =
    fun map[a, b](xs : F[a], f : a -> b) : F[b]
end

// classes: an associated type and a method
pub class Index[Collection, Key] =
    type Output
    fun get(collection : Collection, key : Key) : Output
end

// an associated type with own binders: `Mapped : Type -> Type`; the projection is flat
pub class Container[c] =
    type Element
    type Mapped[t]
    fun map[t](xs : c, f : Element -> t) : Mapped[t]
end

pub class Ord[a] : Eq[a] =
    fun compare(x : a, y : a) : Ordering
end

// a superclass with associated types: the subclass names the projection, it does not redeclare it
pub class Collection[c] : Iterator[c] =
    fun get(collection : c, index : Int) : Iterator::Item[c]
end

// the same for a multi-parameter class: the projection carries every argument
pub class IndexedCollection[c, k] : Index[c, k] =
    fun get(collection : c, key : k) : Index::Output[c, k]
end

// a class alias gives the superclass's type a name under the class's namespace
pub class CollectionNamed[c, k] : Index[c, k] =
    type Output = Index::Output[c, k]
    fun get(collection : c, key : k) : Output
end

// default methods: a `fun` with a body is a default; `required` states the required set
pub class Eq[a] =
    required (eq | neq)
    fun eq(x : a, y : a) : Bool = not(neq(x, y))
    fun neq(x : a, y : a) : Bool = not(eq(x, y))
end

pub impl eq-int : Eq[Int] =
    fun eq(x : Int, y : Int) : Bool = int-eq(x, y)
end

// impls: named; [] type parameters, {} context, `:` head
// a searched impl covers its parameters: each occurs under a constructor or a type lambda
pub impl ord-int : Ord[Int] = ... end
pub impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] = ... end
pub impl functor-result-ok[e] : Functor[fn[t] => Result[t, e]] = ... end
pub impl elements-list[a] : Elements[List[a], a] = ... end                      // the parameter twice: bind, then check
pub impl index-list[a] : Index[List[a], Int] =
    type Output = a
    fun get(xs : List[a], i : Int) : a = xs->List::nth(i)
end
pub impl container-list[a] : Container[List[a]] =
    type Element = a
    type Mapped[t] = List[t]                                        // `Mapped = fn[t] => List[t]`
    fun map[t](xs : List[a], f : a -> t) : List[t] = xs->List::map(f)
end
pub impl iterator-list[a] : Iterator[List[a]] =
    type Item = a                                                  // the superclass impl owns the equation
    fun next(xs : List[a]) : Option[a] = ...
end
pub impl collection-list[a] : Collection[List[a]] =
    fun get(xs : List[a], i : Int) : a = xs->List::nth(i)          // `Iterator::Item[List[a]]` reduces to `a`
end

// explicit universal impls: named and passable, never searched; the head may have free parameters
pub explicit impl to-string-all[a]{show-a : Show[a]} : ToString[a] = ... end
pub explicit impl encode-json-any[a]{to-json-a : ToJson[a]} : Encode[a, Json] = ... end
pub explicit impl into-refl[a] : Into[a, a] = ... end

// the type author opts in: an alias whose head is covering and whose body is an entry (§5.5, §9)
pub impl to-string-person : ToString[Person] = to-string-all[Person]{show-person}
pub impl encode-person-json : Encode[Person, Json] = encode-json-any[Person]{to-json-person}
pub impl into-person : Into[Person, Person] = into-refl[Person]

// a parameterized alias: a covering head, an entry body, no `end`
pub impl to-string-list[a]{show-a : Show[a]} : ToString[List[a]] =
    to-string-all[List[a]]{show-list[a]{show-a}}

// types: slots, lambdas, aliases, the inference placeholder
// Result[Int, _]          App(Result, Int) — `_` is an arity slot
// Pair[_, _]              the constructor itself; warns as redundant
// fn[t] => Result[t, e]   the ok-functor
// Result[t, ?]            `?` is solved by the equation at the use site (§3.6)
type Stack = List[Int]

#[builtin]
pub type Reader[r] = fn[a] => r -> a   // the partial arrow; `Reader[a]`, not `(->)[a, _]`

Functor[Reader[Int]]               // the reader functor
Profunctor[Reader]                 // the arrow as a binary constructor

// constrained functions: [] types, {} dictionaries, () values
fun sort[a]{ord-a : Ord[a]}(xs : List[a]) : List[a] = ...
fun first[a, i]{iter : Iterator[i], Iterator::Item[i] = a}(it : i) : Option[a] = ...  // the ascription is a separate equation
fun first-index(c : impl Index[Int]) : ... = ...                  // hides Collection, Key = Int
fun consume[i]{iter : Iterator[i]}(it : i) : ... =
    iter::next(it)                                                // `next{iter}(it)`
fun describe[a]{show-a : Show[a], eq-a : Eq[a]}(x : a) : String = ...  // one dictionary per binder, comma-separated

// calls write the same three lists in the same order
sort{ord-int}(xs)
sort[Int]{ord-int}(xs)
describe{show-int, eq-int}(1)
describe{eq-a = eq-int, show-a = show-int}(1)   // named entries, any order
describe{eq-a = eq-int}(1)                      // `show-a` is inferred by search
people->sort()
people->sort{ord-person-by-name}()
compare{ord-list{ord-int}}(xs, ys)   // an applied entry: the impl, then its context
compare{ord-a}(x, y)                 // a binding of the enclosing body
ord-int::compare(x, y)               // `compare{ord-int}(x, y)`: a bare impl name qualifies

// local impls and aliases
fun leaderboard(people : List[Person]) : List[Person] =
    local impl by-score : Ord[Person] =
        fun compare(x : Person, y : Person) : Ordering =
            compare(x.score, y.score)
    end in
    people->sort()

impl ord-person-here : Ord[Person] = people::ord-person-by-name
fun leaderboard2(people : List[Person]) : List[Person] =
    local impl by-name : Ord[Person] = people::ord-person-by-name in
    people->sort()

// opaque result types
fun make() : impl Iterator[Item = Int] = ...
fun both() : impl Eq + Ord = ...
fun make-index() : impl Index[Int] = ...   // hides Collection, Key = Int

// pattern matching
match xs with
| Nil => 0
| Cons(x, rest) => x
end
```

## 14. Related designs

- **Haskell** is the source of the ergonomics:
  use sites with no annotations, instances resolved implicitly.
  It is also the source of the lessons not to repeat:
  kind inference and defaulting, overlapping instances without a story,
  undecidable instance resolution, type families and functional dependencies mixed into classes,
  and defaults for ambiguous calls.
  This design takes the call sites and leaves the rest:
  a searched impl covers its parameters, and a generic default is an explicit impl
  that the type opts into with an alias (§5.5).
  It also takes the Rust-style default method and the lexical `required` set
  (Haskell's `MINIMAL`); the Haskell `DefaultSignatures` is the deferred extra (§8.1, §12).
- **Modular Implicits** (White, Bour, Yallop) is the closest relative:
  implicit parameters resolved by structure, explicit provision allowed,
  recursion through derived instances.
  This design takes explicit provision (`{…}` with named binders), named impls,
  explicit universal impls with their aliases, and bounded lexical overrides (local impls);
  it rejects open-scope search and resolution driven by unification with the caller's inference.
- **Modular Type Classes** (Dreyer, Harper, Chakravarty) shows classes and associated types
  living with modules and separate compilation; the placement rules here are its descendant.
- **Dictionary passing** is the classic elaboration (Wadler, Blott);
  the note that a dictionary may be a function of other dictionaries is the same paper's.

## 15. References

- Philip Wadler, Stephen Blott. _How to make ad-hoc polymorphism less ad hoc._ POPL 1989.
- Leo White, Frédéric Bour, Jeremy Yallop. _Modular implicits._ ML Workshop 2014.
- Derek Dreyer, Robert Harper, Manuel Chakravarty. _Modular type classes._ POPL 2007.
- Paterson conditions: the GHC manual, "Undecidable instances";
  the covering rule of §5.2 and the subterm rule of §5.3 are its syntactic counterpart.
- Pipeline and stages: [ADR-0005](../adr/0005-compiler-pipeline.md).
- Modules and placement: [ADR-0004](../adr/0004-module-system.md).
- Interfaces: [ADR-0016](../adr/0016-inter-module-resolution.md).
- Resolved types: [ADR-0017](../adr/0017-resolved-types.md).
- Values as words: [ADR-0018](../adr/0018-values-as-words.md).
- Closures: [ADR-0026](../adr/0026-closure-representation.md).
