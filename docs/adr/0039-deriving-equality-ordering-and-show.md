# Derive equality, ordering, and show structurally

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[`typeclasses.md`](../design/typeclasses.md) §5.6 and [`adts.md`](../design/adts.md) §5
make deriving an ordinary named impl generated from a data type's constructors and fields.
They leave the last mile open:

- which classes are derivable in v1;
- what "structurally" means for `Eq`, `Ord`, and `Show`;
- how an open type, a private constructor, a phantom parameter, or a local data type behaves;
- how a derived impl, which declares no parameters of its own, fits the impl grammar and interface.

Without an exact answer, two implementations can produce different dictionaries,
and the snapshot tests cannot freeze the output.

## Decision Drivers

- A public derived impl is a commitment:
  its behavior follows the field types' impls and is visible to clients.
- A private derive is the escape for a representation detail.
- The generated body is structural and is checked in the data's module,
  against that module's layers.
- The generated body is not in the interface;
  only the head, the context, and the visibility are.
- A derived impl is an ordinary searched impl, so entries, diagnostics, and the IDE can name it.
- No user-defined deriving, no per-field binders, and no deriving for higher-kinded parameters in v1.
- Determinism: the generated dictionary and the derived `Show` text must be a function of the data
  surface and the field impls, not of a hash order.
- Incrementality:
  changing a derived body invalidates the data's module only,
  while changing its head or context invalidates clients.

## Considered Options

For the derivable set:

- **All classes the compiler knows** —
  a closed set that grows by release.
- **Only `Eq`, `Ord`, and `Show` in v1** —
  the three structural classes the design uses in its examples.
- **User-defined deriving** —
  a class declares how to derive itself; deferred.

For `Show`:

- **A constructor-shaped text** —
  `Ctor`, `Ctor(v)`, `Ctor(label = v)`.
- **A user-defined format** —
  a class-level default signature; deferred.
- **A debug format** —
  a separate `Debug` class; deferred.

For the generated impl's parameters:

- **The data's parameters, with no impl parameters** —
  the head is `Class[Data[params]]` and the context binds the data's `TypeVarId`s.
- **Fresh impl parameters** —
  an ordinary `[a]` list; this would duplicate the data's parameters and break identity.

For openness:

- **A public derive sees private constructors** —
  it is a commitment; `private` lowers it.
- **A public derive of an open type is an error** —
  this would make the ordinary abstraction tool unusable.
- **A private derive only** —
  clients could not derive `Eq` for a public type.

## Decision Outcome

Chosen options:

- the derivable set is `Eq`, `Ord`, and `Show`;
- `Eq` is structural equality over constructors and fields;
- `Ord` is constructor declaration order, then lexicographic field order;
- `Show` is the canonical constructor-shaped text;
- a derived impl declares no parameters of its own;
- a public derive sees private constructors and is a deliberate public commitment;
- a private derive is the escape.

### The deriving clause

The clause follows the last constructor of a module or local data declaration:

```mlk
pub data Color = Red | Green | Blue
    deriving color-eq : Eq,
             color-ord : Ord,
             private color-show : Show
```

Each entry is:

```text
['private'] name ':' Class ['{' binders '}']
```

- `name` is the derived impl's name; every impl is named.
- `Class` is a path to a class in the compiler's derivable set.
- `private` lowers the impl below the data's visibility.
  There is no `pub` on a derive; a derive cannot be more visible than its data.
- The optional `{}` block adds per-type context binders, matched by a field type's normal form.
  A binder is written `name : Class[Ty]`, for example `eq-string : Eq[String]`.
  Per-field binders are deferred.
- The clause is written once per data declaration.
  A second clause, or a clause on a non-data item, is a syntax error.
  `deriving` is a contextual keyword only after the constructors of a data.

A local data type derives like a module data type.
Its derived impls are local impls in the same `local` block:
they enter the block's table, are visible in the block's items and its `in` expression,
and never enter an interface.
`private` is redundant on a local derive and warns.
The escape check of [ADR-0035](0035-data-declarations-and-patterns.md) covers the derived dictionary.

### The generated impl

A derived impl is an ordinary named searched impl:

- its name enters the module's impl namespace;
- an entry can pass it;
- diagnostics and the IDE use it;
- it is generated in the data's module and checked there;
- it sees every constructor, including private ones.

Its head is `Class[Data[params]]`, where `params` are the data's own parameters.
It declares no parameters of its own:
the head's variables are the data's `TypeVarId`s, not fresh impl parameters.

Its context is:

- one binder per data parameter that occurs in some field's normal form:
  `{show-a : Show[a]}` for `data Box[a](value : a)`;
- plus the explicit per-type binders the clause writes, in the order written.

A phantom parameter occurs in no field and needs no dictionary;
it gets no implicit binder.
A per-type binder is matched by a field type's normal form and serves every field of that type;
per-field binders are deferred.
An explicit per-type binder that no field uses is a warning.
A binder over the data type itself is rejected:
a recursive field uses the generated impl, not a dictionary supplied for the whole type.

The derives of one clause enter the module's impl table before any of them is checked.
This lets a derived `Ord`'s superclass search see a derived `Eq` from the same clause.
A derive does not implicitly derive a superclass:
`deriving color-ord : Ord` needs `Eq[Color]` from the clause or the module.
If both a class and its superclass are derived and the superclass derive has a per-type binder,
the subclass derive writes the same binder to use the same dictionary.

The generated body is not in the interface.
The interface of a public derived impl contains its head, its context, and its visibility,
exactly as for a hand-written impl.
Changing a constructor changes the generated body but not the impl's interface,
unless the context or the head changes.

### What is derivable

The compiler's derivable set in v1 is:

- `Eq[a]`;
- `Ord[a]`, with superclass `Eq[a]`;
- `Show[a]`.

Their prelude declarations are:

```mlk
pub class Eq[a] =
    required (eq | neq)
    fun eq(x : a, y : a) : Bool = not(neq(x, y))
    fun neq(x : a, y : a) : Bool = not(eq(x, y))
end

pub class Ord[a] : Eq[a] =
    fun compare(x : a, y : a) : Ordering
end

pub class Show[a] =
    fun show(x : a) : String
end
```

Each has one parameter of kind `Type` and no associated types.
A class with more than one parameter is not derivable in v1.
A class with an associated type is not derivable in v1:
"structurally" does not define the equation.
A class the compiler does not know how to derive is an error at the clause,
and the data declaration gets no partial derive.

A data type is derivable when:

- every parameter has kind `Type`;
- it has at least one constructor;
- it is not a higher-kinded parameter family.

An empty data type does not derive:
there is no constructor to generate a structural body.
A data type with a higher-kinded parameter does not derive:
the generated context would need a higher-kinded class.

### `Eq`

The generated `eq` is structural:

```text
eq(x, y) =
    match x with
    | C1(...) => match y with
                 | C1(...) => field-eq-1 && ... && field-eq-n
                 | _ => false
                 end
    | ...
    end
```

- Two values are equal when they have the same constructor and every full field is equal,
  in the full field order: header fields first, then own fields.
- Each field is compared by the field type's `Eq` dictionary.
- A recursive field uses the generated `Eq` impl.
- A field of a data parameter uses the generated parameter binder.
- A concrete field uses a per-type binder if the clause wrote one, and search otherwise.
- An `Eq` derive provides the `eq` member and satisfies `required (eq | neq)`.
  The class's default `neq` is kept.
- An `Eq` derive on an open type includes private alternatives.
  A client that sees only the public ones still gets a total `Eq`;
  the private alternatives are compared by the generated body.

### `Ord`

The generated `compare` is:

```text
compare(x, y) =
    compare-constructor-order(x, y)
    then compare-fields-lexicographically(x, y)
```

- Constructors are ordered by their declaration order in the data type,
  including private alternatives.
  A public derive on an open type therefore exposes the private alternative order;
  that is a deliberate commitment, and `private` is the escape.
  A single private constructor has one constructor, so its order is trivial.
- Values of the same constructor compare their full fields lexicographically:
  header fields first, then own fields, in declaration order.
  This is the semantics of Rust's derived `Ord`:
  variants by declaration order, fields in declaration order, lexicographic.
- Each field is compared by the field type's `Ord` dictionary.
- Equality is the `Eq` superclass; `Ord` does not duplicate it.
- A recursive field uses the generated `Ord` impl.
- A field of a data parameter uses the generated parameter binder.
- A concrete field uses a per-type binder if the clause wrote one, and search otherwise.
- An `Ord` derive provides the `compare` member.
  It needs `Eq[Data]` from the same clause or the module;
  an `Ord` derive does not implicitly derive `Eq`.
- An `Ord` derive on an open type includes private alternatives in the order.
  A client that sees only the public constructors still gets a total `compare`;
  the private alternatives are ordered by the generated body.

The result constructors are `Ordering::Less`, `Ordering::Equal`, and `Ordering::Greater`.

### `Show`

The generated `show` is the canonical constructor-shaped text, using the visible pattern name:

- a public constructor uses its constructor name;
- a single private constructor with a type pattern uses its public type pattern name `T`,
  never the private constructor's own name;
- a private alternative in an open multi-constructor type uses its private name;
  a public derive that chooses to print it is a deliberate commitment;
- a nullary constructor is `Ctor`;
- a constructor with positional fields is `Ctor(v1, v2, …)`;
- a constructor with named fields is `Ctor(label1 = v1, label2 = v2, …)`;
- the fields are written in the full field order: header fields first, then own fields;
- each field is shown by the field type's `Show` dictionary;
- a recursive field uses the generated `Show` impl;
- a field of a data parameter uses the generated parameter binder;
- a concrete field uses a per-type binder if the clause wrote one, and search otherwise;
- a single positional field is `Ctor(v)`; a single named field is `Ctor(label = v)`.

The standard `Show[String]` impl defines the spelling of a string, including quoting and escapes.
The derived `Show` calls it; it does not define its own string format.

A `Show` derive provides the `show` member.
It has no superclass.

### Visibility and abstraction

- A derived impl's default visibility is the data's.
  `private` lowers it to the module's own; there is no `pub`.
- A public derive of a private data type is not allowed:
  a derive cannot rise above its data.
- A private derive of a public data type is allowed.
  It is an ordinary impl for that module's search, passable by name inside the module,
  and it does not enter the interface.
- A public derive on an open type can print a private alternative's name,
  order by a private alternative order, or compare a private representation.
  That is a deliberate public commitment.
  A single private constructor with a type pattern is shown through its public type pattern name,
  so its own name does not leak.
  If the behavior is an implementation detail, use `private` or a hand-written impl.
- A private derive keeps the structural semantics changeable inside the data's module.
  It does not shadow anything outside that module.

### Diagnostics

A deriving error is reported at the clause:

- the class is not derivable, or has the wrong arity;
- the class has an associated type, or more than one parameter;
- the data has a higher-kinded parameter;
- the data is empty;
- a per-type binder is over the data type itself;
- a per-type binder is unused (warning);
- a field type has no impl and the clause supplies no binder;
- a derived name collides with another impl of the module;
- a public derive of a private data, or a `pub` on a derive;
- a local derive with a `private` modifier (redundant, warning).

A field with no matching binder is not an error by itself:
the search may find an impl in the module.
The error is reported when the search fails, with the field's span and the goal.

## Positive Consequences

- The derived dictionary is a pure function of the data surface and the field dictionaries.
- `Eq`, `Ord`, and `Show` have one deterministic behavior that snapshots can freeze.
- A public derive is an ordinary impl: it can be named, passed, and diagnosed.
- A private derive keeps a representation detail inside its module.
- Local data derives like module data, without entering an interface.
- A derived impl declares no parameters of its own, so the data's `TypeVarId`s are the only
  variables in its head.

## Negative Consequences

- The derivable set is closed in v1; a new class needs a compiler release.
- `Ord` on an open type exposes the private alternative order if the derive is public.
- `Show` has one canonical shape; a different user format needs a hand-written impl.
- Per-field binders and user-defined deriving are deferred.
- A derived `Ord` still needs an `Eq` dictionary from the clause or the module;
  deriving one does not derive the other.

## Links

- Data declarations and local data are [ADR-0035](0035-data-declarations-and-patterns.md).
- Classes, impls, and the `required` formula are
  [ADR-0036](0036-classes-impls-associated-types.md).
- Goal resolution and dictionaries are [ADR-0037](0037-goal-resolution-and-dictionaries.md).
- Interface and incrementality rules are
  [ADR-0038](0038-identity-interfaces-incrementality.md).
- Representation is [ADR-0040](0040-representation-of-data-and-dictionaries.md).
- The design is [`typeclasses.md`](../design/typeclasses.md) §5.6 and
  [`adts.md`](../design/adts.md) §5.
- The first implementation touches [`mlkc-lower`](../../crates/mlkc-lower) and
  [`mlkc-typeck`](../../crates/mlkc-typeck).
