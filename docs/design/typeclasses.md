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
- Escape hatches: impls are named, and one can be passed at a call site explicitly.

Non-goals of the first version (each one is in §12):

- kind polymorphism; kind inference; kind-level abstraction beyond `fn[t] => …` in types;
- overlapping impls with priorities; defaulting; "most specific wins";
- functional dependencies; injectivity of associated types;
- deriving; default methods; law checking;
- effect handlers as implicit arguments; dynamic dispatch.

## 3. The type language

### 3.1 Kinds are lexical and ground

A kind is `Type` or an arrow `k -> k` (right-associative); it is ground — it has no variables.
A parameter may carry a kind annotation, and an omitted kind means `Type`:

```mlk
class Functor[F : Type -> Type] =
    fun map[a, b](xs : F[a], f : a -> b) : F[b]
end

data Result[ok, err]         // both parameters default to Type
```

Kind checking is bottom-up with no metavariables:

- an application of a constructor of kind `k1 -> k2` to an argument of kind `k1` has kind `k2`;
- anything else is an error at that node;
- every binder — a `data` parameter, a class parameter, a `fun` parameter, an impl parameter (§5.1) —
  has its kind written, or `Type` by default; a use never determines a kind.

There is no unification of kinds, no kind metavariables, and no defaulting.
A kind annotation is written `Name : Kind` — the `:` of a parameter annotation —
so the shape is `[F : Type -> Type]`; `::` is rejected, it is path syntax.

Kind polymorphism is deliberately deferred (§11.2).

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
every `Result[Int, _]` and every `Result[Int, Str]` becomes an arity error _at the mention site_,
not a silent re-interpretation somewhere later.
An application whose slots are all `_` is the constructor itself:
it is not an error, and it warns as redundant.

Holes are trailing only.
A hole before a supplied argument (`Result[_, Int]`) could only mean an abstraction,
and the language has no implicit lambdas;
the error suggests the explicit form: `fn[ok] => Result[ok, Int]`.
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
impl functor-result-ok[e] : Functor[fn[t] => Result[t, e]] = ... end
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
- **equation**: `Index::Output[List[Str], Int]` reduces to `Str`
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

### 3.5 Type aliases

Aliases exist and are ordinary: transparent, parameterized, non-recursive.

```mlk
type Stack = List[Int]
type Entry = Result[Str, Int]
```

Expansion happens when a type is resolved, and a cycle in the alias graph is a static error.
Recursive types are `data` (nominal) and never aliases;
that is the only restriction an alias carries.
An alias is part of an interface and means the same in every module that imports it.

### 3.6 The inference placeholder

There are two holes in the syntax of a type, and they are different things:
`_` is structural — an unsupplied slot of an application, which makes a partial application (§3.2) —
and `?` is the inference placeholder: a use-site metavariable the checker solves for.

```mlk
r->map[fn[t] => Result[t, ?]](f)  // the ok-functor; the err is solved by the equation at the site
ord-map[?, Str]                   // for `impl ord-map[k, v] : Ord[Map[k, v]]`: v pinned, k solved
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

## 4. Associated types

A class may declare associated types:

```mlk
class Index[Collection, Key] =
    type Output
    fun get(collection: Collection, key: Key): Output
end
```

An associated type is a function of the class's parameters:
`Index::Output` has arity equal to the class's arity and lives in the class's namespace.
It is applied with the same slot discipline as a constructor (§3.2):
`Index::Output[List[Str], Int]`.
Inside the class body, `Output` abbreviates `Index::Output[Collection, Key]`.

An impl gives the equation:

```mlk
impl index-list[a] : Index[List[a], Int] =
    type Output = a
    fun get(xs : List[a], i : Int) : a = xs->List::nth(i)
end
```

The equation means: for every `a`, `Index::Output[List[a], Int]` reduces to `a`.
Reduction is forward-only:
the impl is found from the class parameters (the head), never from the result.
There is no injectivity and no functional dependency in the first version (§12).

The equation system must terminate:
an equation may only recur on strictly smaller arguments,
the same subterm condition that §5.3 puts on contexts.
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

A constraint may ascribe an associated type — `{iter : Iterator[i, Item = a]}`.
The ascription is a _given_ equation: inside the body `Item[i]` reduces to `a`,
and a caller discharging the constraint must satisfy it —
the impl chosen at the call must have the same equation.
It is scoped to the signature that writes it: its subject is a parameter of that signature,
so no type outside can see a different normal form, and the interface carries the fact (§3.4).
It obeys the termination rule above, like any equation.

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
impl ord-int : Ord[Int] = ... end
impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] = ... end
```

An impl is `impl NAME[PARAMS]{CONTEXT} : HEAD = MEMBERS end`.
The body is opened by `=` and ended by `end`; the members are `fun` and `type` declarations,
and a `fun` member carries no `end` of its own.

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

The name lives in the module, like any entity, and is imported like one.
The name is not used by the search: search matches heads.
A name is what explicit passing (§10.1), diagnostics, and the IDE use.

**Recommendation: every impl is named.** Arguments:

- explicit passing is total: every impl can be named at a call site,
  including when it is shadowed by a nearer layer;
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
or a parameter of the impl — a _bare_ argument, which holds for every type (§5.5).
The variables of a head are the impl's declared parameters (§5.1)
and the binders of a `fn`; nothing is bound implicitly.

```mlk
impl show-pair[a, b]{show-a : Show[a], show-b : Show[b]} : Show[Pair[a, b]] = ... end
impl functor-result-ok[e] : Functor[fn[t] => Result[t, e]] = ... end
impl encode-json-any[a]{to-json-a : ToJson[a]} : Encode[a, Json] = ... end
```

Restrictions (the coherence-friendly subset):

- a head with no constructor at all — every argument bare — is _blanket_:
  it has no type to anchor it, so §5.5 gives it its place and its termination argument;
- every declared parameter occurs in the head;
  one that occurs only in the context cannot be inferred from a goal,
  so the impl could never be selected;
- a parameter does not occur twice in the head — no nonlinear patterns;
- a `fn` in a head wraps a pattern again, so it cannot make a variable a head:
  `fn[t] => Result[t, e]` is a pattern, `fn[t] => f[g[t]]` is not
  (matching under it stays first-order; composition of constructors is a `data` wrapper, as in Haskell).

### 5.3 Contexts

The `{}` block of an impl lists the dictionaries this one is built from,
the same way a constrained function binds its own (§8.2):
one named binder per constraint.
Every argument of a constraint is either a parameter of the head — a _bare_ argument passed on,
which keeps the goal's own term (§5.5) — or a _proper subterm_ of an argument of the head;
the constraint's variables must be pattern variables of the head:

```mlk
impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] = ... end  // ok: a is a proper subterm of List[a]
impl encode-json-any[a]{to-json-a : ToJson[a]} : Encode[a, Json] = ... end  // ok: a is bare
impl show-list[a]{s-la : Show[List[a]]} : Show[List[a]] = ... end  // rejected: not smaller
```

This is a conservative, syntactic version of the Paterson conditions;
it guarantees that context reduction and impl search terminate.
A later version may relax it deliberately; the first version does not.

A bare argument is the one place where the measure does not shrink:
the constraint keeps the goal's own term, and §5.5 says why that cannot loop.

The block does not name every dictionary an impl is built from:
an impl of a subclass also carries the dictionaries of the superclasses
(`impl ord-list[a]` embeds an `Eq[List[a]]`),
and the subterm condition leaves no way to ask for one when it is not a proper subterm.
Where that dictionary is found, and what a choice between alternates means, is open (§11.7).

### 5.4 Placement

Public impls keep [ADR-0004](../adr/0004-module-system.md)'s placement rules:
an impl lives next to the class, next to the implemented type,
or next to a type used as a parameter.
The search set of §7.2 is exactly the set of modules those rules allow,
so the rule and its consumer cannot drift apart.

Local and private impls are scoped and do not violate this:
their effect never leaves the body or the module that declares them.

### 5.5 Blankets and bare parameters

A head argument that is a parameter of the impl is _bare_: the impl holds there for every type.
A head with a constructor beside it is anchored by that constructor;
a head with none — every argument bare — is a _blanket_ impl, and it matches every goal of its class.

```mlk
impl encode-json-any[a]{to-json-a : ToJson[a]} : Encode[a, Json] = ... end
// every `ToJson` type in the JSON column; `Encode[Person, Xml]` is not its business
impl to-string-all[a]{show-a : Show[a]} : ToString[a] = ... end
// every type at all
```

Bare arguments are what a multi-parameter class wants most:
one impl per fixed column (`Json`, `Xml`, …) instead of one impl per type,
and columns tell such impls apart, so they do not collide with each other.

Three rules keep them inside the design:

- **Placement.** A blanket head mentions no type, so §5.4 leaves it one place:
  next to the class. It lives in the module that declares the class.
  That is what keeps the closed set a function of the goal (§7.2):
  the class's module is in the set of every goal of that class, whatever its arguments are.
  A head with a bare argument and a constructor needs no rule of its own:
  the constructor anchors it, and the goal carries that constructor's module (§7.2).
- **Contexts.** §5.3 lets a constraint argument be a bare parameter, which is what a blanket needs:
  `{show-a : Show[a]}`, not `{show-la : Show[List[a]]}`.
  The allowance does not grow the goal:
  a parameter is instantiated by an argument of the goal, and the subgoal keeps that term.
- **Acyclicity.** A project-wide check over interfaces rejects a cycle among blanket impls:
  `C[a]` derived from `D[a]` and `D[a]` derived from `C[a]` has no finite derivation,
  so it is reported once, where it is declared, and not at every use.
  It is the same kind of pass as the coherence check of §6: it reads interfaces and is cheap.
  Only blanket steps can cycle: a bare argument passes the goal's own term on,
  but the constructor beside it in a mixed head is not nameable by any constraint —
  a constraint argument is a parameter or a proper subterm (§5.3) —
  so the goal that step left cannot be built again.

What one does to resolution:

- it is an alternative like any other impl:
  a goal that matches it and something else is an ambiguity error whose fix is an entry (§10.1),
  so adding a blanket never silently re-chooses for code that compiled (§6);
- two blankets for one class share their head:
  every use of the class is ambiguous, which is the design saying "derive the class one way";
  a bare argument in a mixed head has no such effect — its column tells it apart;
- a local or private impl shadows a blanket for its body or module (§9),
  and that is how a specific case is written without priorities —
  the nearer layer wins, and the choice stands where it is made;
- §7.3's step 3 counts only impls that tell the candidate splits apart:
  a blanket matches every candidate and settles none.

### 5.6 Derived impls

Deriving is designed here and deferred for the first version (§12):
a `data` declaration may derive impls for the classes the compiler knows how to derive,
and one clause names them — `NAME : CLASS` per entry.

```mlk
pub data Color = Red | Green | Blue deriving color-eq : Eq, color-ord : Ord, private color-show : Show
```

- A derived impl is an ordinary impl (§5.1): its name enters the module, an entry can pass it (§10.1),
  and diagnostics and the IDE use it.
- The class has a single parameter (`Show`, `Eq`, `Ord`, …): the head is that class applied to the data
  (`Eq[Color]`), and the head's variables are the data declaration's (§5.1):
  a derived impl declares no parameters of its own.
- The context is one binder per data parameter (`{show-a : Show[a]}` for `data Box[a]`), which §5.3 admits.
  A field of a concrete type needs no context: the body finds its impl in the closed set,
  and a recursive field finds the impl being derived the same way (§7).
- Visibility is inherited from the data, and an entry may lower it with `private`:
  above, `color-eq` and `color-ord` are public with the data, `color-show` is the module's own.
  `pub` raises what a declaration leaves private, `private` lowers what it leaves public,
  and a derive cannot rise above its data (§9).
- The members are generated structurally from the constructors and the fields,
  and checked in the data's module against that module's layers (§7) —
  so a private impl of the module can take part in them.
- Which classes are derivable is the compiler's set; a class cannot declare itself derivable.
  A class with associated types can be derived privately only for a private data —
  a public data's head is not sealed, so its derive is public (§4);
  a class with more than one parameter is not derivable in the first version —
  which argument the data type would take is a decision of its own.
- A public derived impl is a commitment: its behavior follows the field types' impls.
  A private one is how a module specializes over a public blanket for its own type (§5.5, §9)
  without making every use ambiguous, and how it keeps the structural semantics changeable.

## 6. Coherence

Two regimes, split by whether a class has associated types.

- **A class with associated types requires strict uniqueness.**
  No two public impls for the same class may have unifiable heads.
  A project-wide pass checks this over the impl tables in interfaces;
  it reads only interfaces and is cheap.
  Rationale: the equations of §4 must have exactly one result.
  A sealed non-public impl (§4) is in no interface;
  an overlap with it is an ambiguity at the use, never a silent choice.
- **A class without associated types allows alternates.**
  Several impls may match one goal;
  the choice is made by layer and by explicit passing (§7).
  There are no priorities, no "most specific wins", and no backtracking.
  An ambiguity that no layer and no explicit argument resolves is an error,
  and it is always resolvable, because every impl is named (§5.1).
  A blanket impl (§5.5) unifies with every head of its class:
  for a class with associated types it can be that class's only impl,
  and for one without it turns every use that some other impl also matches
  into a reported ambiguity.

"Adding an impl" is therefore one of two things for code that already compiles:

- a previously failing goal now succeeds (error → success);
- a use site becomes ambiguous (a loud error).

It never silently re-chooses for code outside the module that gained the impl.
Inside the declaring module (or body, for a local impl) it does change resolution —
that is the point of the layers.

## 7. How a goal is discharged

A goal is a class applied to arguments: `Ord[Int]`, `Functor[Result[Int, _]]`.
Discharging tries, in this order:

1. **Braced givens** — the lists introduced at the call site, innermost first (§10.1).
2. **Assumptions** — the `{}`-bound dictionaries of the enclosing function or impl (§8.2, §5.3).
   The caller's explicit choice wins over any impl.
3. **Local impls**, innermost scope first (§9).
4. **Private impls** of the current module (§9).
5. **The closed set** of public impls (§7.2).

Match quality is about the dictionaries in hand:
a binder or an entry offers the goal it names and the superclass projections of it,
and such a source is matched in two passes — the named goals first,
the projections only when no name takes the goal.
More than one match in one pass is an error; a projection never competes with a name.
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
There is no backtracking and no search inside a failed match.

A goal that contains `Error` is treated as discharged,
so one mistake makes one diagnostic ([ADR-0017](../adr/0017-resolved-types.md)).

### 7.2 The closed set

For a goal `C[t1, …, tn]`, the candidate modules are:

- the module of `C`;
- the module of every type constructor occurring in the arguments, at any depth, in normal form.

This is [ADR-0004](../adr/0004-module-system.md)'s placement rule read as a computation:
those are exactly the modules that may hold an impl for this goal.
The set is computed from the goal alone, before any table is read,
so a failed search still reads those tables and depends on them (§7.6).

Subgoals of a matched impl's context are discharged recursively, each with its own set.

Cost: a handful of modules for a typical type, bounded by the size of the goal.
There is never a project-wide scan.

**Impls are not imported.**
A public impl is found by type, not by name;
names are imported only to pass an impl explicitly (§10.1).
This is a deliberate difference from Haskell (instances arrive through imports, with orphan rules)
and from scope-based givens in other languages:
here the search set is a function of the goal's type,
which is what makes the search closed and cacheable.

### 7.3 Flexible goals and splits

Inside a body a goal may still contain inference variables.
If the head is not known the constraint is deferred;
an unresolved goal at the end of the body is an ambiguity error — there is no defaulting.

The interesting case is a flexible application against a constructor spine.
Worked example: `r->map(f)` with `r : Result[Int, Str]`
and `map : fun[F, a, b]{functor-f : Functor[F]}(xs : F[a], f : a -> b) : F[b]`.
The equation is `F[a] = Result[Int, Str]` with both `F` and `a` unknown.
There are finitely many _splits_:

- `F = Result[Int, _]` (the constructor applied to its first argument), `a = Str` — maps the `err` parameter;
- `F = fn[t] => Result[t, Str]`, `a = Int` — maps the `ok` parameter.

The rule:

1. enumerate the finitely many splits of the equation;
2. keep those consistent with every other equation at the site —
   a known expected type usually leaves exactly one;
3. if more than one remains, keep those whose goal (`Functor[F]`) has a matching impl
   in its closed set, counting only impls that tell the candidates apart —
   one matching every candidate (a blanket, §5.5) settles none of them;
4. exactly one survivor decides;
   zero or more than one survivors is an ambiguity error that lists the candidates.

A caller can choose the split instead of letting the rule find it:
naming the dictionary — `r->map{functor-result-ok}(f)` —
instantiates `F` from the impl's head (§10.1) and leaves nothing to step 3;
it is also what an ambiguity in step 3 asks for.
Writing the instantiation is the other way —
`r->map[fn[t] => Result[t, ?]](f)`, or with the whole type when it is known —
and the `?` is solved by the same equation (§3.6).

Step 3 is the only place where impl tables influence type inference.
It is deliberately last, the candidate set is finite and small,
and it is loud: adding the second impl turns every previously unannotated site into an error,
never into a silent re-choice.

Step 3 reads the impl tables of the constructors occurring in the candidate splits,
which are exactly the constructors of the equation's type;
so the invalidation argument of §7.6 holds for the deferred case too.

### 7.4 Failure and diagnostics

A goal that cannot be discharged is an error that reports:

- the goal and its normal form;
- the braced lists and the layers tried, with the impls that matched in each;
- for a flexible goal, the candidate splits and why each survivor was excluded;
- for a blanket match (§5.5), the subgoal of its context that failed;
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
class Index[Collection, Key] =
    type Output
    fun get(collection: Collection, key: Key): Output
end
```

- The body is opened by `=`, ended by `end`;
  the members are `type` and `fun` declarations.
- A `fun` declaration carries no `end` of its own.
- A class is a namespace: `Index::get`, `Index::Output`.
  The module imports what it needs: `use std::classes::Index::{self, get}`.
- There are no methods as a language mechanism:
  `list->get(0)` is `get(list, 0)` ([ADR-0012](../adr/0012-split-the-dot-operator.md)).
- A class is neither a type nor a value:
  constraints are their own syntactic layer (the `{}` block of a function or an impl),
  there is no `Constraint` kind, and no class as a parameter of a class in the first version.

Superclasses:

```mlk
class Ord[a] : Eq[a] =
    fun compare(x : a, y : a): Ordering
end
```

`Ord[a]` entails `Eq[a]`:
a dictionary of `Ord[a]` embeds one of `Eq[a]`,
and the methods of a superclass resolve under the subclass's constraint.

### 8.2 Constrained functions

```mlk
fun sort[a]{ord-a : Ord[a]}(xs : List[a]) : List[a] = ...
```

The constraints are a `{}` block between the type parameters and the value parameters,
and each is a named binder: `ord-a : Ord[a]`.
The declaration reads like the call (`sort[Int]{ord-int}(xs)`):
`[]` types, `{}` dictionaries, `()` values, in that order at both ends (§10.1, §13).
The name is what explicit passing refers to inside the body (§10.1),
and what a printed derivation labels this dictionary with.

Constraints are not types and do not appear in the type of `sort`;
they are discharged at every call site of `sort` (§7).

An argument may hide its type and its bound behind `impl`:
`fun first[a](iter : impl Iterator[Item = a]) : Option[a]` is
`fun first[a, i]{iter : Iterator[i, Item = a]}(iter : i) : Option[a]` —
the ascription travels with the bound (§4).
The argument is universal like any other, not existential: the caller picks the type.
The bound takes its name and its location from the parameter,
so the body can pass it on (`next{iter}(it)`) and a printed derivation can write it,
and it comes after the written binders, in parameter order (§10).
A parameter carrying `impl` is named, carries one class, and `impl` stands at the top of its type;
a second class, a nested `impl`, or a wildcard parameter is written in the explicit form.

### 8.3 Pattern matching, for reference

```mlk
match xs with
| Nil => 0
| Cons(x, rest) => x
end
```

A `match` is ended by `end`; `fun` declarations are not.

## 9. Local and private impls

```mlk
fun leaderboard(people: List[Person]): List[Person] =
    local impl by-score : Ord[Person] =
        fun compare(x : Person, y : Person) : Ordering =
            compare(x.score, y.score)
    end in
    people->sort()
```

- A local impl is a declaration with `local … in`, like `local fun`.
  It is visible from its declaration to the end of the enclosing body.
- It shadows outer layers for the rest of the body,
  and it is passable by name like any impl.
- A local impl of a class with associated types needs a head sealed to the body —
  a type that no other body can name (§4).
- A private impl is a plain `impl` without `pub`: module-visible,
  a participant in the search of this module's bodies only,
  and a shadow of public impls of the same class for this module
  (`pub impl` is the public spelling; a non-public impl of a class with associated types needs a sealed head, §4).
- Closures may capture the dictionary a local or private impl resolves to,
  like any value ([ADR-0026](../adr/0026-closure-representation.md)).
- A diagnostic says which layer won: "`by-score` (local, line …) was chosen".

Local impls are the design's answer to the ergonomics that Modular Implicits get from open scoping:
an override is lexical, explicit, named, and bounded.

## 10. Dictionaries and code

- A class compiles to a **dictionary**: a record whose fields are the methods
  as function values, plus a field per superclass dictionary.
- An impl compiles to a dictionary value;
  an impl with a context compiles to a dictionary **constructor**:
  a function from the context's dictionaries to this dictionary.
- A function with constraints takes one hidden dictionary parameter per constraint,
  in the order the binders are written in its `{}` block,
  then the `impl` arguments in parameter order (§8.2).
  Each call discharges its goals to dictionary expressions:
  an assumption, a global impl value, a constructor application, or an explicit argument (§10.1).
- There is no runtime search: every dictionary is a value built statically.
- A dictionary may be recursive: the members of an impl may use the impl itself (§7),
  and its value is built as a knot.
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
A braced list after a callee, before the argument list, is a list of _dictionary expressions_.
An entry is `name[type-arguments]{entries}`; its head is one of two names:

- an impl, which the entry passes as the dictionary it is;
- a constraint binder of an enclosing body (§8.2, §5.3),
  which the entry passes as the dictionary that binder holds.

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
  with `impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]]` and two `Ord[Int]` alternates,
  `compare{ord-by-magnitude}(xs, ys)` fixes the element order
  while the outer `Ord[List[Int]]` still comes from search.
- An **applied entry** (`ord-list{ord-by-magnitude}`) is a given too,
  and its braces are the innermost list for the goals of its context.
  A gap falls through to the enclosing lists and to search,
  and that is deliberate: generic code needs the fall-through,
  so a sealed subtree as an enforced mode is not expressible (§12).
  A tree is kept closed by completeness instead:
  every entry head is a name — an impl for constructor-headed goals,
  a binding for parameter goals — so a resolved derivation can be written,
  printed, and pasted back whole (§8.2).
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
  A binder of an enclosing body is nearer than any module entity of the same name, and wins;
  a shadowed impl is still nameable by a path, a shadowed binder is not nameable at all.
- Braces do not collide with anything in expressions:
  records are written with their constructor (`Record(x = 1)`),
  and rows and effects, when they arrive, are type-level syntax.

Open question: effect handlers may later want the same call-site postfix.
If they do, the resolution must be by what the callee demands
(an instance vs a handler), never by a name-lookup order (§11.1) —
and the declaration's `{}` slot is where that demand is written.

### 10.2 Opaque result types

```mlk
fun make() : impl Iterator[Item = Int] = ...
fun both() : impl Eq + Ord = ...
fun many() : List[impl Show] = ...
```

- `impl BOUNDS` in result position declares a fresh **opaque type** `O`
  with the bounds and associated-type ascriptions written there.
  Several bounds are written `impl Eq + Ord`;
  an `impl` may stand anywhere in the result type, and each occurrence is its own opaque type,
  so `List[impl Show]` is a list of one hidden type.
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
- A caller cannot build the bound dictionaries statically, so the value carries them:
  a value of an opaque type is a **package** — a heap record holding the word
  and one dictionary per bound, superclasses riding inside them;
  the package is one word ([ADR-0018](../adr/0018-values-as-words.md)).
  A method call on it reads the dictionary from the package;
  passing it to a constrained function passes that dictionary as the hidden argument.
- The defining module checks conformance where the body is:
  the returned type must be an instance of the bounds,
  and every ascription must hold after reduction.
- `impl Iterator[Item = Int]` pins the associated type for callers;
  without the ascription `Item[O]` stays a stuck, opaque form — usable, not reducible.
- Changing the hidden type is a body change:
  nothing about it is in the interface, so no other module is invalidated for checking;
  an optimizer that joins bodies may still see it (§10.3).

### 10.3 Optimization: devirtualization and specialization

Specialization has two meanings, and the design treats them apart.

- **Language-level specialization** — overlapping impls where a more specific head wins (Rust's).
  It is rejected, for the same reason alternates carry no priorities (§6):
  adding an impl would silently re-choose for code that already compiles.
  A program that wants a specific dictionary at one site passes it with `{}` (§10.1);
  one that wants another interpretation for a type wraps the type (§4).
- **Code-level specialization** — an optimizer cloning or devirtualizing code — needs nothing from the language,
  and the design already records what it needs:
  every discharged goal in a `CheckedBody` names the chosen impl,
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

1. **Effects and `{}`.** Braces are taken for dictionaries at a call and at a declaration (§10.1, §8.2);
   decide the effect-handler syntax when effects are designed.
   If a handler wants the same call-site postfix,
   the resolution must be by what the callee demands,
   and that demand is now written in the declaration's `{}` slot.
2. **Kind polymorphism.** Deferred; see §12 for what would be needed to add it.
3. **A nonlinear head.** `impl convert[a] : Convert[List[a], a]` — one parameter twice in the head —
   is rejected (§5.2), and much of what one wants a mixed head for looks like this
   (`Convert [a] a` in Haskell). Matching would stay one-way: bind the first occurrence,
   check the later ones. Termination and coherence are untouched. Revisit.
4. **`->` as a constructor.** `fn[b] => a -> b` is the current spelling for its partial application;
   a dedicated spelling may follow.
5. **Visibility spelling.** `pub impl` for a public impl and a plain `impl` for a module-private one (§9):
   confirm the default, and the diagnostic for "an impl exists but is not `pub`".
6. **Language-level specialization.** Rejected (§10.3); confirm.
7. **Superclass dictionaries of an impl (§5.3).**
   Building the dictionary of `impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]]`
   also needs the dictionaries of `Ord`'s superclasses — an `Eq[List[a]]` —
   and the context cannot ask for one:
   `Eq[List[a]]` is not a proper subterm of the head, so §5.3 rejects it.
   Open: whether that goal is discharged when the impl is checked or when it is selected,
   where the chosen impl is recorded, and how a choice between alternates is named.
8. **A match whose context cannot be discharged (§5.5).**
   Matching is by head (§7.1), so an impl whose context fails is a candidate still:
   with a blanket `C[a]` derived from `D[a]` and a structural `C[Int]`,
   a use of `C[Int]` is ambiguous even where no `D[Int]` exists.
   Filtering the candidates by discharging their contexts is a bounded check
   that starts to look like backtracking; the named entry is the fix today.

## 12. Deferred features

- **Kind polymorphism**: kinds with variables, `data Compose[f : k2 -> k1, …]`,
  `Fix` over binary constructors, proxy patterns.
  Adding it changes kind checking from equality to matching;
  it is additive to the design (declarations annotate kinds either way),
  but it ends "kinds are ground" and is therefore its own decision.
- Functional dependencies and injectivity of associated types.
- Generic associated types (parameters on an associated type).
- Standalone type families (equations outside classes).
- Overlapping impls with priorities; defaulting; default methods.
- Deriving; the design is in §5.6, and within it a class with more than one parameter.
- Effect handlers as implicit arguments.
- Dynamic dispatch.
- First-class dictionaries: a class application as a value type and an impl as a term —
  a dictionary bound, passed as an ordinary argument, returned, stored
  (which would also make assumptions ordinary parameters).
- Sealed braced subtrees as an enforced mode (§10.1).
- Whole-program monomorphization; code-level specialization is not a language feature (§10.3).

## 13. Syntax reference

```mlk
// kinds: omitted means Type; an annotation is `Name : Kind` (§3.1)
data Result[ok, err]
class Functor[F : Type -> Type] =
    fun map[a, b](xs : F[a], f : a -> b) : F[b]
end

// classes: an associated type and a method
class Index[Collection, Key] =
    type Output
    fun get(collection : Collection, key : Key) : Output
end

class Ord[a] : Eq[a] =
    fun compare(x : a, y : a) : Ordering
end

// impls: named; [] type parameters, {} context, `:` head
impl ord-int : Ord[Int] = ... end
impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] = ... end
impl functor-result-ok[e] : Functor[fn[t] => Result[t, e]] = ... end
impl to-string-all[a]{show-a : Show[a]} : ToString[a] = ... end  // blanket: lives with the class
impl encode-json-any[a]{to-json-a : ToJson[a]} : Encode[a, Json] = ... end  // a bare argument: one column
impl index-list[a] : Index[List[a], Int] =
    type Output = a
    fun get(xs : List[a], i : Int) : a = xs->List::nth(i)
end

// types: slots, lambdas, aliases, the inference placeholder
// Result[Int, _]          App(Result, Int) — `_` is an arity slot
// Pair[_, _]              the constructor itself; warns as redundant
// fn[t] => Result[t, e]   the ok-functor
// Result[t, ?]            `?` is solved by the equation at the use site (§3.6)
type Stack = List[Int]

// constrained functions: [] types, {} dictionaries, () values
fun sort[a]{ord-a : Ord[a]}(xs : List[a]) : List[a] = ...
fun first[a](iter : impl Iterator[Item = a]) : Option[a] = ...   // universal sugar (§8.2)

// calls write the same three lists in the same order
sort{ord-int}(xs)
sort[Int]{ord-int}(xs)
people->sort()
people->sort{ord-person-by-name}()
compare{ord-list{ord-int}}(xs, ys)   // an applied entry: the impl, then its context
compare{ord-a}(x, y)                 // a binding of the enclosing body

// local impls
fun leaderboard(people : List[Person]) : List[Person] =
    local impl by-score : Ord[Person] =
        fun compare(x : Person, y : Person) : Ordering =
            compare(x.score, y.score)
    end in
    people->sort()

// opaque result types
fun make() : impl Iterator[Item = Int] = ...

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
  This design takes the call sites and leaves the rest.
- **Modular Implicits** (White, Bour, Yallop) is the closest relative:
  implicit parameters resolved by structure, explicit provision allowed,
  recursion through derived instances.
  This design takes explicit provision (`{…}` with named binders), named impls,
  and bounded lexical overrides (local impls);
  it rejects open-scope search and resolution driven by unification with the caller's inference.
- **Modular Type Classes** (Dreyer, Harper, Chakravarty) shows classes and associated types
  living with modules and separate compilation; the placement rules here are its descendant.
- **Dictionary passing** is the classic elaboration (Wadler, Blott);
  the note that a dictionary may be a function of other dictionaries is the same paper's.

## 15. References

- Philip Wadler, Stephen Blott. _How to make ad-hoc polymorphism less ad hoc._ POPL 1989.
- Leo White, Frédéric Bour, Jeremy Yallop. _Modular implicits._ ML Workshop 2014.
- Derek Dreyer, Robert Harper, Manuel Chakravarty. _Modular type classes._ POPL 2007.
- Paterson conditions: the GHC manual, "Undecidable instances".
- Pipeline and stages: [ADR-0005](../adr/0005-compiler-pipeline.md).
- Modules and placement: [ADR-0004](../adr/0004-module-system.md).
- Interfaces: [ADR-0016](../adr/0016-inter-module-resolution.md).
- Resolved types: [ADR-0017](../adr/0017-resolved-types.md).
- Values as words: [ADR-0018](../adr/0018-values-as-words.md).
- Closures: [ADR-0026](../adr/0026-closure-representation.md).
