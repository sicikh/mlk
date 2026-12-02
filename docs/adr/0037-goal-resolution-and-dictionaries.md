# Discharge goals deterministically and compile dictionaries and opaque packages

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[`typeclasses.md`](../design/typeclasses.md) §7 and §10 fix the shape of goal resolution:
a closed set of modules, lexical layers, usable candidates, explicit entries,
dictionaries, and opaque result types.
The design leaves the last mile open:

- how a flexible goal that is not the worked `F[a] = Result[Int, String]` split is handled;
- when a deferred constraint becomes an ambiguity, and what exactly is deferred;
- how packages of opaque result types participate in the same discharge;
- what a `CheckedBody` records, and how a printed derivation can be replayed.

This record answers those questions.
The class and impl surface is [ADR-0036](0036-classes-impls-associated-types.md).
The type language is [ADR-0034](0034-canonical-type-language.md).
The interface and driver keys are [ADR-0038](0038-identity-interfaces-incrementality.md).
The representation of a dictionary and a package is
[ADR-0040](0040-representation-of-data-and-dictionaries.md).

## Decision Drivers

- Search is closed and bounded:
  the modules that may hold a relevant impl are computed from the goal alone,
  before any table is read.
- A failed search is a read of the tables it tried and depends on them;
  the driver keys it like any other input.
- There is no runtime search:
  every dictionary is a value built statically.
- No defaulting and no silent re-choice:
  an unresolved goal at the end of a body is an error.
- Adding a searched impl either makes a failing goal succeed or makes a use ambiguous.
- Every choice a compiler made can be written down as an entry and replayed.
- An explicit entry is a choice, not a candidate; its context is never filtered.
- An associated-type class has strict uniqueness and no splits;
  a class without associated types may have alternates and finite splits.
- An opaque result type hides its type but carries its dictionaries in the value.

## Considered Options

For the search set:

- **A closed set computed from the goal** —
  the class module and the modules of the constructors in the arguments.
- **A project-wide scan** —
  every impl table is read for every goal.
- **Import-driven search** —
  impls arrive through imports, as in Haskell.

For flexible goals:

- **Defer every goal with an inference variable** —
  resolve at the end of the body, or report ambiguity.
- **Enumerate finite splits and use impl tables as a last discriminator** —
  the design's rule; exactly one survivor decides.
- **Use unification with the caller's inference everywhere** —
  open-scope search; rejected.

For dictionaries:

- **Dictionary passing** —
  a class is a record, an impl is a value or a constructor of records.
- **Monomorphization** —
  compile a copy per instantiation.
- **Dynamic dispatch** —
  look up the dictionary at runtime; rejected.

For opaque result types:

- **A package value** —
  the hidden word and one dictionary per bound.
- **The hidden type in the interface** —
  a monomorphizing compiler would need it; this one does not.
- **No opaque result types** —
  defer the feature.

## Decision Outcome

Chosen options:
a closed set from the goal,
the layer order of the design,
finite splits only for a flexible application against a constructor spine,
a bare flexible argument is deferred and never instantiated by search,
dictionary passing with no runtime search,
and opaque result types as packages.

### The shape of a goal

A goal is a class applied to arguments: `Ord[Int]`, `Functor[Result[Int, _]]`.
A constraint is not a type and does not appear in a function's type;
a constrained function is not a value, and only a call discharges its constraints.
A function with constraints takes one hidden dictionary parameter per binder,
in the order the binders are written, then the `impl` arguments in parameter order.

Discharging tries, in order:

1. **Braced givens** — the lists written at the call site, innermost first.
2. **Assumptions** — the `{}` binders of the enclosing function or impl.
   The caller's explicit choice wins over any impl.
3. **Local impls** visible at the use site, one flat layer.
4. **Private impls** of the current module.
5. **The closed set** of public searched impls.

Within a search layer (3–5), a candidate is **usable** when its context can be discharged.
A candidate whose context has a goal with no candidate is dropped.
A candidate whose context is ambiguous or still flexible stays,
so the ambiguity remains loud.
A layer with matching heads but no usable candidate still counts as matched:
the search does not fall through to an outer layer,
and the error lists the candidates and their failed contexts.
The filter applies to classes without associated types.
With associated types, the equations must stay canonical, so a failed context is an error.

An explicit entry is a choice, not a candidate:
an entry whose context fails is an error and is never filtered.
An explicit impl is not in any layer; only an entry can name it.

Match quality is about the dictionaries in hand:
a binder or an entry offers the goal it names and the superclass projections of it.
A source is matched in two passes — the named goals first,
the superclass projections only when no name takes the goal from that source.
More than one match in one pass is an error.
A projection never competes with a name from the same source.
Across sources, the layer order decides:
a projection found in a nearer layer wins over a name found in a farther one.
The search layers (3–5) match heads one-way, with no projections.

An impl's own body may discharge a goal by the impl it belongs to:
a recursive field finds the impl being derived, and the dictionary is a recursive value.

### The closed set

For a goal `C[t1, …, tn]`, the candidate modules are:

- the module of `C`;
- the module of every type constructor occurring in the arguments, at any depth, in normal form.

Builtins and prelude types live in the prelude module, which is included like any other:
`(->)`, `Reader`, `Int`, `String`, and the standard classes all resolve there.
An associated-type projection contributes the module of its class and the constructors of its
arguments, at any depth.

The set is computed from the goal alone, before any table is read,
so a failed search still reads those tables and depends on them.
Subgoals of a matched impl's context are discharged recursively, each with its own set.
An explicit impl is in its module's table but is never a candidate of search;
a failed goal reads it to name it in the diagnostic.

There is no project-wide scan.
The candidate modules are exactly the modules the placement rule of
[ADR-0004](0004-module-system.md) allows for the goal.

### Matching

Matching is one-way and first-order:

- the goal is matched against the head;
- pattern variables bind subterms;
- both sides are compared in normal form;
- a repeated parameter binds at its first occurrence, and later occurrences are checked;
- there is no backtracking and no search inside a failed match.

Matching under a type lambda is first-order and alpha-equivalent:
the lambda's binders are rigid, a pattern variable binds only subterms outside them,
and no pattern variable is instantiated to a binder.
`fn[t] => Result[t, t]` does not match `fn[u] => Result[u, e]`;
`fn[t] => Result[t, e]` matches `fn[t] => Result[t, Int]` with `e = Int`.
A type in normal form is a lambda or a spine, never both;
η-normalization makes `fn[t] => Result[Int, t]` the spine `Result[Int, _]`.
The strict-uniqueness pass unifies heads under the same rigid-binder rule.

A goal that contains `Error` is treated as discharged,
so one mistake makes one diagnostic.

### Flexible goals and splits

Inside a body a goal may still contain inference variables.
The rule is:

- **A goal whose class head is unknown is deferred.**
  A goal whose class head is known but whose argument contains an inference variable is deferred
  when no assumption, entry, or split decides it.
- **A bare flexible argument is not instantiated by search.**
  `Ord[?]` and `Ord[a]` with `a` unknown are deferred until `a` is known.
  Search does not pick an impl to make `a` a constructor application;
  that would be defaulting or open-scope inference, and both are rejected.
  If the body ends with the goal still unresolved, it is an ambiguity error.
- **A flexible application against a constructor spine may split.**
  The interesting case is `F[a] = Result[Int, String]` with both `F` and `a` unknown.
  Enumerate the finitely many splits:
    - `F = Result[Int, _]`, `a = String`;
    - `F = fn[t] => Result[t, String]`, `a = Int`.
      Keep the splits consistent with every other equation at the site.
      If more than one remains, keep those whose goal has a usable impl in its closed set,
      counting only impls that tell the candidates apart.
      An impl that is usable for exactly one candidate settles the others.
      An impl whose context succeeds for one split and fails for another discriminates.
      Only the closed set is consulted; braced givens, assumptions, and local or private impls do not
      guide a split.
      Exactly one survivor decides.
      More than one is an ambiguity error listing the survivors.
      Zero is a no-impl error listing the splits and why each was excluded.
- **A split is not enumerated for a class with associated types.**
  Different splits would give a projection different normal forms.
  The caller names the dictionary or writes the instantiation.
- **Flexible-vs-flexible equations and a lambda on the right-hand side are deferred.**
  They are retried when either side becomes rigid.
  At the end of the body they are an ambiguity error.
  No rule infers a lambda for an unsolved application.
- **A `?` is solved by the equation at the site.**
  It is not a stored type and it does not survive the body.
  A trailing `?` says what an omitted tail says; `f[Int, ?]` is `f[Int]` and warns as redundant.

A caller can choose a split explicitly:

- name the dictionary: `r->map{functor-result-ok}(f)`;
- write the instantiation: `r->map[fn[t] => Result[t, ?]](f)`, or the whole type when it is known.

The split rule is the only place where impl tables influence type inference.
It is deliberately last, the candidate set is finite and small, and it is loud:
adding the second usable impl turns every previously unannotated site into an error,
never into a silent re-choice.

### Braced lists and entries

A call writes its slots in the order the declaration binds them:
type arguments in `[]`, dictionaries in `{}`, values in `()`.
The same three lists appear in the same order at both ends.

A braced list after a callee and before the argument list is a comma-separated list of
**dictionary expressions**.
They are not terms:
an entry stands only there, and a dictionary cannot be bound, passed, or stored as a value.
A `{}` list is positional or named:

- `{show-int, eq-int}` fills the binders in declaration order;
- `{eq-a = eq-int}` fills the binder `eq-a`.

A binder is filled at most once.
An omitted binder is inferred by search.
A named entry names a binder of the callee, not a class member.

An entry is `name[type-arguments]{entries}`.
Its head is one of two names:

- an impl, which the entry passes as the dictionary it is;
- a constraint binder of an enclosing body, which the entry passes as the dictionary it holds.

An explicit impl is an impl, so the first case covers it.
Its type arguments instantiate its free parameters, and its context is the entry's braces,
or the search at the use when they are left open.
An explicit impl is never a search candidate, so an entry is the only way to use it directly.
The type author's alias is the usual way to make it available to search.

A dictionary name qualifies a member:
`d::m[Ts]{own}(args)` is `C::m[Ts]{d, own}(args)`, where `C` is the dictionary's class.
For a superclass member, `C` is the superclass and `d` is its projection from the dictionary.
`d` is a constraint binder or a bare impl name whose head fixes its parameters, not a value.
An explicit universal impl with free parameters uses the entry form.
`m` is a `fun` member of `C` or of a direct superclass; more than one match is an ambiguity.
`d::m` is a call; `fn(x) => d::m(x)` is the value form, and `d::m` alone is not a value.

The class dictionary is the first goal of a class-qualified call:
`C::m[Ts](args)` leaves it to search, and `C::m[Ts]{d}(args)` writes it as the first entry.
The qualifier is a dictionary, not a value, and a call whose class dictionary neither is
written nor found is the class call's own unsatisfied goal.

The lists are lexical layers of resolution:

- discharging a goal walks the enclosing lists innermost-outward, then assumptions, then the layers;
- within one list a goal matches at most one entry in a pass; more is an ambiguity;
- a **flat entry** (`ord-by-magnitude`) is a given for the whole subtree below its list;
- an **applied entry** (`ord-list{ord-by-magnitude}`) is a given too,
  and its braces are the innermost list for the goals of its context;
- a gap falls through to the enclosing lists and to search;
- every entry must be used at least once; an unused one is an error.

An entry may determine remaining type arguments from its own head:
passing `{ord-int}` where `Ord[a]` is wanted fixes `a = Int`.
This is explicit and allowed, unlike the implicit split of §7.3.

A name resolves like any name, imports included.
A binder or a local impl of an enclosing body is nearer than any module entity of the same name.
A binder and a local impl share the body's lexical context namespace, which forbids shadowing.

### Dictionaries and code

- A class compiles to a **dictionary**:
  a record whose fields are the methods as function values,
  plus a field per superclass dictionary.
- An impl compiles to a dictionary value.
  An impl with a context compiles to a dictionary constructor:
  a function from the context's dictionaries to this dictionary.
  Its superclass fields come from the impls chosen where it is declared.
- A function with constraints takes one hidden dictionary parameter per constraint,
  in the order the binders are written, then the `impl` arguments in parameter order.
  Each call discharges its goals to dictionary expressions:
  an assumption, a global impl value, a constructor application, or an explicit argument.
- There is no runtime search.
  Every dictionary is a value built statically.
- A dictionary may be recursive:
  the members of an impl may use the impl itself, and its value is built as a knot.
  Recursion is allowed only through a member function:
  the dictionary constructor's context may not name the impl being declared,
  directly or through an alias, unless the cycle passes through a function value.
  An unguarded cycle is an error.
- A defaulted member is the class's default function applied to the dictionary being built.
  An impl's override replaces the field.
  The dictionary is a knot, so a default that calls another member sees the override.
- A dictionary is a heap record, a word like any value.
- There is no monomorphization:
  a generic function is compiled once and dictionaries flow as values.
  Specialization is an optimizer concern.

### Opaque result types

```mlk
fun make() : impl Iterator[Item = Int] = ...
fun both() : impl Eq + Ord = ...
```

- `impl BOUNDS` in result position declares a fresh opaque type `O` with the bounds and
  associated-type ascriptions written there.
  Each occurrence is its own opaque type.
- The hidden type is the class's first parameter.
  The written arguments are the remaining parameters.
  An associated-type ascription is written by name.
  For a multi-parameter class the remaining arguments and the ascription share the `[]` list:
  `impl Index[Int, Output = String]`.
  A class whose implementing type is not its first parameter cannot be written in this form.
- An `impl` in a class member's result, a type alias, or a data field is not a function result and is
  rejected; the named form or a data wrapper is used.
  A nested occurrence such as `List[impl Show]` is deferred; the container would need a dictionary
  witness in its representation.
- The interface contains exactly what the signature says:
  `O`, its bounds, and its ascriptions.
  It does not contain the hidden type.
  The interface pass reads signatures and never bodies.
- The hidden type is unnameable in source, its own module included.
  No impls can be written for `O`.
  Its only methods are those of its bounds.
- A caller cannot build the bound dictionaries statically, so the value carries them:
  a value of an opaque type is a **package** —
  a heap record holding the word and one dictionary per bound, with superclasses riding inside.
  The package is one word.
  A method call on it reads the dictionary from the package.
  Passing it to a constrained function passes that dictionary as the hidden argument.
  With several bounds, a superclass goal is matched by the named bound first and by the superclass
  projection second.
- The defining module checks conformance where the body is:
  the returned type must be an instance of the bounds, and every ascription must hold after reduction.
- `impl Iterator[Item = Int]` pins the associated type for callers.
  Without the ascription, `Iterator::Item[O]` stays a stuck, opaque form:
  usable, not reducible.
- Changing the hidden type is a body change.
  Nothing about it is in the interface, so no other module is invalidated for checking.
  An optimizer that joins bodies may still see it.

A package is a source of dictionaries at a use site:
when an opaque value is passed to a constrained function,
the checker reads the package's dictionary for the required bound.
It is not a search candidate and it is not a nameable entry.
A printed derivation marks it as the value's witness, not as an impl name.

### What a check records

`CheckedBody` gains a record per discharged goal:
the goal, its normal form, the chosen source, and the dictionary expression.

The source is one of:

- `Impl` — a searched impl;
- `Binder` — a constraint binder;
- `Entry` — an explicit entry;
- `Projection` — a superclass projection;
- `Package` — the witness of an opaque value.

The record is what the optimizer and the derivation printer read.
It is data, not text; rendering belongs to the host.

### Failure and diagnostics

A goal that cannot be discharged is an error that reports:

- the goal and its normal form;
- the braced lists and the layers tried, with the impls that matched in each,
  and which of them were usable;
- the subgoal that made each dropped candidate unusable;
- a non-public impl of the current module that would have matched;
- an explicit impl that would have matched, with the entry that would pass it;
- for a flexible goal, the candidate splits and why each survivor was excluded;
- an entry that was never used, and the list it sits in.

The error is data, not text.

## Positive Consequences

- The search set is a function of the goal, so a failed search is a keyed read, not a global fact.
- A flexible goal has one rule: defer, split only where the equation is finite,
  and report at the end.
- Every resolution can be printed as entries and pasted back.
- Explicit universal impls make the generic default available without a searched blanket.
- Opaque packages let a hidden type carry its dictionaries without putting the hidden type in the
  interface.
- No runtime search and no monomorphization keep the backend small.

## Negative Consequences

- A bare flexible goal is not solved by search; the source needs an annotation or an entry.
- A caller must name a split for an associated-type class; there is no inference fallback.
- Every entry must be used; a speculative entry is an error.
- The `{}` syntax is taken by dictionaries, so effect handlers and other implicit arguments need a
  separate design.
- Opaque packages carry a dictionary per bound; a package is not free.

## Links

- Classes and impls are [ADR-0036](0036-classes-impls-associated-types.md).
- The type language is [ADR-0034](0034-canonical-type-language.md).
- Identity, interfaces, and driver keys are
  [ADR-0038](0038-identity-interfaces-incrementality.md).
- Dictionary and package representation is
  [ADR-0040](0040-representation-of-data-and-dictionaries.md).
- The design is [`typeclasses.md`](../design/typeclasses.md) §§7–10.
- The first implementation touches [`mlkc-typeck`](../../crates/mlkc-typeck),
  [`mlkc-hir-ty`](../../crates/mlkc-hir-ty), and [`mlkc-mir-build`](../../crates/mlkc-mir-build).
