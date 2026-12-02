# Declare algebraic data types and match them exhaustively

- Status: proposed
- Date: 2026-12-02

## Context and Problem Statement

[`adts.md`](../design/adts.md) designs ML-family sums and products:
one nominal type with constructors, ordered fields, total labels, private constructors,
pattern matching, exhaustiveness, local data, and deriving.
The design notes settle most of the semantics but leave four decisions open:

- **Q4**: is a total label a header field, a label repeated in every constructor, or both;
- **Q8**: is a total selector a first-class value, and what is the identity of a generated selector;
- **Q9a**: may a local data type capture a type parameter of the enclosing function;
- **Q13**: is one-field representation erasure a language guarantee,
  and is there a `newtype` keyword.

The type language is fixed by [ADR-0034](0034-canonical-type-language.md).
The representation is fixed by [ADR-0040](0040-representation-of-data-and-dictionaries.md).
This record answers the surface, typing, exhaustiveness, identity, and local-data questions.

## Decision Drivers

- A data declaration is surface:
  its parameters, constructors, field types, labels, and visibility are in the interface,
  and no pass reads a body to learn what a type is.
- Adding a public constructor or a public field is a visible change;
  a private constructor is the escape that lets an open published type grow
  without rechecking its clients.
  The first private constructor of a closed type changes the type pattern or the open flag and
  rechecks clients once.
  A single private constructor with a cased type name also exposes a public type pattern,
  so the type stays matchable.
- Pattern disambiguation is lexical:
  a constructor begins with an uppercase letter, a binding does not.
- Field access is total or it does not exist;
  a partial selector is not a language feature.
- Exhaustiveness is a static error with a witness, and redundancy is a warning.
- Local data is a nominal type of one body and cannot escape.
- The grammar and lowering must stay small:
  a short form, an explicit form, a header form, and an empty form are the whole surface.
- The identity model of [ADR-0010](0010-stable-entity-identity.md) and the interfaces of
  [ADR-0016](0016-inter-module-resolution.md) must stay stable.
- Incrementality:
  adding another private constructor to an open type must not invalidate its clients,
  and changing a local type must invalidate only its body.

## Considered Options

For total labels:

- **Header fields only** —
  every total label has one declaration and one entity;
  a repeated constructor field is never a selector.
- **Repeated fields only** —
  a label in every constructor is total;
  there is no header syntax.
- **Both** —
  a header field is the single-entity form,
  and a repeated label with the same type in every constructor is also total.

For selectors:

- **Both forms are first-class values** —
  a header selector is a declared entity,
  and a repeated total label gets a generated selector entity.
- **Only the field-read form** —
  `value.label` is total, but `T::label` is not a value.
- **Only header selectors are first-class** —
  a repeated total label supports `.label` but no `T::label`.

For local data capture:

- **Forbid capturing the enclosing function's type parameter** —
  a local data type takes the type as its own parameter.
- **Allow the capture** —
  the local data and its local impls become parameterized by the function's type variables.

For erasure:

- **Guarantee it for every one-constructor/one-field shape** —
  including a public type whose only constructor is private and exposes a type pattern.
- **Guarantee it only for a closed shape** —
  an open type is always tagged, so private alternatives can be added without rechecking clients.
- **Leave it to the optimizer** —
  no language guarantee.

## Decision Outcome

Chosen options:

- **Q4: both forms.**
  A header field is total;
  a label declared in every constructor with the same type, after substituting the data's parameters,
  is also total.
  The header is the canonical single-entity form with one doc comment, one go-to, and one stable position.
- **Q8: both selector forms are first-class.**
  A header selector is a declared data-level entity.
  A repeated total label gets a generated selector entity,
  with a stable identity derived from the data type and the label.
- **Q9a: a local data type may not capture the enclosing function's type parameter.**
  If it needs that type, it declares its own parameter.
- **Q13: erasure is a language guarantee only for a closed one-constructor/one-field type.**
  A single private constructor with a cased type name exposes the type pattern `T(...)`,
  so such a one-constructor type is closed and erased.
  A caseless type name cannot form a type pattern; such a type is open and tagged.
  An open type, which has at least one private constructor not covered by a type pattern,
  is tagged; the precise representation is
  [ADR-0040](0040-representation-of-data-and-dictionaries.md).
  There is no `newtype` keyword in v1; the shape is the contract.

### Declarations

```text
DataDecl =
    attributes: AttributeList
    visibility: 'pub'?
    'data'
    name: Name
    parameters: TypeParameters?
    ( Fields '=' '|'? Constructor ('|' Constructor)*
    | '=' '|'? Constructor ('|' Constructor)*
    | Fields
    )?
    deriving: DerivingClause?
```

The four forms are:

- **short**: `pub data Person(name : String, age : Int)`;
- **explicit**: `pub data Expr = Var(String) | Bin(lhs : Expr, op : BinOp, rhs : Expr)`;
- **header**: `pub data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)`;
- **empty**: `pub data Void`.

A short form is the explicit form with one constructor named after the type.
A leading `|` after `=` is optional; the examples write it when the declaration spans lines.
A header field is declared once and is the first field of every constructor.
A constructor with no own fields is a bare name and still has the header fields.
A constructor with no header fields and no own fields is nullary.
An empty declaration whose type is not `#[builtin]` is an empty type.
`#[builtin]` with no constructors is an opaque builtin whose values the compiler knows.

A field list is non-empty.
`data T()` is not a singleton: it is a syntax error.
A zero-field singleton is written `data T = T`, and `data T` is the empty type.
This keeps the empty type and the nullary constructor visibly different.

Every data parameter is an explicit binder with a lexical kind;
an omitted kind is `Type`.
The data's kind is the curried kind of its parameters.
A parameter list is mandatory when the data has parameters;
`data Result` is a nullary type, not one with inferred parameters.
A parameter that occurs in no field is a phantom parameter and is not warned.
No constructor may constrain its parameters, and there is no GADT return type or existential field.

### Constructors, fields, and labels

- A constructor is `T::Ctor`, except the primary constructor,
  whose name is the type's name and which is also a bare value name.
- A constructor's **own fields** are written in its parentheses;
  its **full fields** are the header fields followed by its own fields.
  The full field list is its arity.
- A constructor with two or more full fields names every field.
  A constructor with no header and exactly one own field may write it positionally.
  A constructor with a header names every own field, because the header fields are named.
- A constructor's own field may not repeat a header label.
- A constructor is a value of an exact-arity function type.
  It is not partially applicable, but it can be passed where a function of that arity is expected.
  Named function parameters are a separate planned feature;
  this record fixes only the constructor side of the shared call syntax.
- A constructor call's type arguments are the data's parameters;
  a call may pin them with its `[]` list (`Option::Some[Int](1)`).
  They are the data's parameters, not fresh ones.
- A constructor with a single positional field has only the positional call and pattern.
  A constructor with a single named field has both the positional and the named form.
- A constructor call is all positional or all named.
  A named call supplies every full field, in any order, once.
  Mixing, a missing field, an unknown field, and a duplicate field are errors.
  Arguments are evaluated left to right, then the value is created.
- A constructor pattern uses the same rule over the full field list.
  A field that is not bound is written `_`; omitted named fields are not a v1 feature.
- A nullary constructor is a bare value or a bare pattern, not `Ctor()`.

A label is total when:

- it is a header field; or
- it is declared in every constructor with the same type,
  after substituting the data's parameters in normal form.

A total label has two forms:

- a field read `value.label`;
- a selector value `T::label : T[params] -> FieldType`.

A label that is not total has neither form; the diagnostic names the constructors that lack it
and suggests `match`.
A single-constructor data type has every named field total.
A positional field has no label and is reachable only by a pattern.

A field type may mention:

- the data's parameters;
- other data types and aliases;
- function types and applications;
- an associated-type projection that is canonical at the declaration,
  subject to the normalization of [ADR-0034](0034-canonical-type-language.md)
  and the equations of [ADR-0036](0036-classes-impls-associated-types.md).

It may not mention a local type unless the data itself is local,
and it may not mention an opaque result type.
It is interface content, so it may not contain `?`.
It must have kind `Type`;
`_` leaves an arrow and is a kind error in a field.

Fields are strict: a field expression is evaluated before the constructor value exists.
There is no strictness annotation and no lazy field in v1.

### Visibility and openness

A data type is `pub` or module-private.
A constructor is as visible as its data, unless it is marked `private`.
`private` means invisible outside the declaring module:
it is neither constructible nor nameable in an expression or a pattern.
Inside the module it is ordinary: constructible, matchable, and visible to the IDE.
`pub` is not written on a constructor, and a constructor cannot be more visible than its data.
`private` on a constructor of a private data type is redundant and warns.

A public data type with exactly one constructor is **single-constructor**.
When that constructor is private, the type exposes a generated **type pattern** `T(...)`:

- `T` is the type's name; the pattern is not a value and is not a constructor call;
- it matches the sole constructor and has that constructor's full field list;
- the private constructor's own name remains unavailable outside the module.

A public data type with more than one constructor has no type pattern.
A `private` constructor in such a type is a private alternative.
A type pattern follows the case convention: its name is the type name,
so a caseless type name cannot form one.
Such a type has no type pattern and is open when its only constructor is private.

A public data type is **closed** for matching when every constructor is public,
or when it has exactly one private constructor and therefore a type pattern.
It is **open** when at least one constructor is private and is not covered by a type pattern.
A match on an open type requires a wildcard for the private alternatives.
A single-constructor type with a private constructor is closed and **construction-opaque**:
clients can match its type pattern and read its visible fields, but cannot construct a value.

A header field is as visible as its data, even when a constructor is private.
The fields of the sole private constructor of a single-constructor type are visible through the type
pattern; a named field is total and has a public selector.
A field of a private constructor in a multi-constructor type is not visible outside.
A repeated total label is public only when every constructor is public or is the sole private
constructor with a type pattern, and every field is visible.
Therefore a multi-constructor open type exposes only header fields as public total labels outside
its module, while a single-constructor private type exposes its type pattern and its total labels.

A private constructor is not imported by `use` outside its module, and `T::Ctor` does not resolve.
A type pattern is not a value: `T(...)` is a pattern, and an expression `T(...)` is an error.
`use T` imports the type, which is what makes the type pattern nameable.

A private data type has no public selectors outside;
inside, its labels follow the same rules.
There are no private fields in v1:
a field is as visible as its constructor for patterns and reads,
or as visible as the data for a header field.

```mlk
pub data Email(value : String) = private MkEmail
```

`Email` has one private constructor.
Outside the module:

- `Email::MkEmail` and `MkEmail` do not resolve;
- `Email(value)` is the public type pattern;
- `Email::value` is the public selector, and `email.value` is the total field read;
- a value can be passed, stored, matched, and read, but not constructed.

The type is closed, the type pattern is exhaustive, and the representation is the string's word.
Adding a second private constructor removes the type pattern, opens the type, and rechecks clients;
adding a third private constructor changes no public interface.

A public data type with no type pattern and at least one private constructor is open.
The open flag is part of the data interface; it is true exactly when some constructor is not
covered by a public constructor name or a type pattern.
The interface lists the public constructors and the type pattern, when there is one;
it never lists a private constructor's own name.

### Patterns

A match is an expression:

```mlk
match value with
| Expr::Var(name) => name
| Expr::Bin(lhs, op, rhs) => ...
end
```

The leading `|` is optional for the first arm and required between arms.
`end` is required.
Arms are tried in order, the scrutinee is evaluated once, and all arms have one type.
A match may have no arms; that is the eliminator of an empty type.

The v1 patterns are:

- `_`, the wildcard;
- a binding name;
- a literal pattern;
- a constructor pattern, positional or named;
- a **type pattern** `T(...)`, for a single private constructor;
- a parenthesized pattern.

A constructor pattern uses the full field list.
A nullary constructor is a bare path.
A type pattern uses the same full field list and the same positional-or-named rule as the constructor
it views; it is not a value and cannot be used in an expression.
A nullary type pattern is the bare type name.
Nested patterns are ordinary.

The v1 pattern language omits:

- or-patterns, which would collide with the arm separator;
- guards;
- `as`-patterns;
- range patterns;
- record-rest patterns;
- omitted fields in a named pattern;
- view patterns, active patterns, and pattern synonyms.

Each is a separate feature.

The case convention is lexical:

- a constructor begins with an uppercase letter;
- a value binding begins with a lowercase letter or a caseless letter;
- a qualified `T::Ctor` path is a constructor path;
- a bare uppercase name in a pattern is a constructor or a type pattern;
- a bare lowercase or caseless name is a binding;
- a call-shaped pattern with a lowercase name is an error.

A binding may not use an uppercase name.
Two bindings of one name in one pattern are an error.

Field labels are not value names and may have any case;
a named argument's label is a field label.
A type may have a caseless name, but its primary constructor would be caseless and invalid;
such a type uses an explicit cased constructor.
A constructor and a value name cannot have the same spelling;
the primary constructor is the one constructor also in the module's value namespace.
A binding shadows an outer binding of the same name.
A constructor alias in a `use` declaration must be uppercase;
a lowercase alias is a value alias and is not usable as a constructor pattern.

A `let`, a function parameter, and a lambda parameter take only **irrefutable** patterns.
A pattern is irrefutable when it is:

- a wildcard or a binding;
- a constructor pattern of a closed data type with exactly one constructor
  and irrefutable fields;
- a parenthesized irrefutable pattern.

An open type is refutable even when only one constructor is visible.
A refutable `let` or parameter pattern is an error with a suggestion to use `match`.

### Typing

- A constructor's type is the data's parameters, then the full field types, then the data.
  The `forall` is implicit; a constructor owns no type parameters of its own,
  and its parameters are the data's `TypeVarId`s.
- A positional pattern supplies all full fields in order;
  a named pattern maps each label to its field.
  The scrutinee is unified with the constructor's result,
  and each subpattern is checked against the corresponding field type
  after substituting the data's parameters.
- A variable pattern binds the scrutinee type, a wildcard binds nothing,
  and a literal pattern requires the literal's type.
- The checker does not refine types by patterns.
  There is no GADT equality and no existential field.
- Outside its module, a private constructor's own name (`T::Ctor`) does not resolve,
  in an expression or in a pattern.
  The type pattern `T(...)` is nameable in a pattern;
  using `T(...)` in an expression is a visibility error, not a type error.
  A local data type outside its `local` block is a name-resolution error.
- A constructor or literal pattern on an opaque result type is an error.
- A field read requires the receiver's type to normalize to a data type
  with a public total label visible at the site.
  A field read on a type parameter is not a data field read;
  a class associated type or method plays that role.
  A field read on an opaque type is an error.
- A selector path `T::label` is checked like any value path.
  Its type parameters are the data's parameters.

### Exhaustiveness and redundancy

The check is a usefulness analysis over the pattern matrix
(a Maranget-style algorithm), extended with the open/closed distinction.

- A **closed** data type has every constructor public,
  or has exactly one private constructor and therefore a type pattern.
- An **open** data type has at least one private constructor that is not covered by a type pattern.
- A closed type is exhaustive when every public constructor and its type pattern, if any, is covered.
  An empty closed type has no constructors; the empty match is exhaustive.
- An open type is exhaustive only with a wildcard.
  The diagnostic says the type is open and requires `_`; it does not list private constructor names.
- A type with no public constructor and no type pattern is open outside its module;
  the only exhaustive match there is a wildcard.
- `Bool` has exactly two values; `true` and `false` cover it exhaustively,
  and a third arm is redundant.
- `Int` and `String` have infinitely many values; a wildcard is required,
  and duplicate literal arms are redundant.
- `Unit` has one value; a wildcard is exhaustive.
- A non-exhaustive match is an error with a witness.
- A redundant arm is a warning naming the covering arms.
- An empty match is exhaustive only for an empty closed type.
  On a non-empty type, an open type, a type variable, or an opaque type it is non-exhaustive.
  Its type is the expected type or a fresh type variable; MIR lowers it to an unreachable term.
- A wildcard on an empty type is redundant; the empty match is the canonical eliminator.
- A header label is a field every constructor has, not an alternative;
  it does not change exhaustiveness.

A pattern match reads the data interface:
its public constructor table, its type pattern (if any), and its open flag.
A failed match still depends on that interface.
Adding a public constructor invalidates clients that match on the type.
Adding a private constructor to a type that had no private constructor, or to a single-constructor
type, removes or changes the type pattern, changes the open flag, and invalidates clients once.
Adding another private constructor to an already open type changes no public interface and does not
invalidate clients.

### Recursion, builtins, and the prelude

Data declarations in one module are mutually recursive and may be written in any order.
Recursion goes through a data type, not through a type alias.
An alias is transparent and has no constructors of its own:
`type P = Person` does not create a `P` constructor, and a pattern writes `Person`.
A field read on an alias still works because the receiver's type is normalized before the label
lookup; a selector is named by the data type, not by the alias.
A data type may refer to an alias that refers back to the data type;
the alias graph stays acyclic.
There is no positivity check.
A recursive field may be a function; a value of such a type is a function, not an infinite tree.

The primitive types are opaque builtins:

```mlk
#[builtin] pub data Int
#[builtin] pub data String
#[builtin] pub data Unit
#[builtin] pub data Bool
```

Their values are literals.
The compiler's builtin set is closed; a user declaration cannot carry `#[builtin]`.
`Bool`, `Unit`, `Int`, and `String` have the exhaustiveness rules above.
The ordinary prelude types are user data:

```mlk
pub data Option[a] = None | Some(a)
pub data Result[ok, err] = Ok(ok) | Err(err)
pub data List[a] = Nil | Cons(head : a, tail : List[a])
pub data Ordering = Less | Equal | Greater
```

Their constructors are imported explicitly.
A prelude re-export is a named import, not a glob.
A module's own constructor shadows a prelude one by the ordinary rules.
`String` is the builtin string type everywhere; `Str` is retired.

### Local data

A `local` block may declare a data type.
The block's items are written between `local` and `in`;
the expression after `in` is the body.
The single-item form is `local data Box = Box(String) in …`.

```mlk
fun parse-and-index(input : String) : Int =
    local
        data Box = Box(String)
        impl index-box : Index[Box, Int] =
            type Output = String
            fun get(box : Box, i : Int) : String = ...
        end
    in
    ...
```

A local data type has every feature of a module data type:

- parameters and kinds, including higher-kinded parameters;
- recursion and mutual recursion;
- the short, explicit, header, and empty forms;
- header fields and total labels;
- private constructors, which are redundant on a local item;
- a deriving clause, whose derived impls are local impls in the same block.

The differences are:

- it may not be `pub`; a local item has no interface;
- `private` on a local constructor is redundant and warns;
  the block is the whole visibility of the type, so no type pattern is generated;
- its field types may mention its own parameters and module-level types,
  but not a type parameter of the enclosing function;
- it cannot escape the block.

The capture restriction is the answer to Q9a.
A local data that captured the function's type parameter would make a local impl over it capture that
parameter, and the sealed-head rule of [ADR-0036](0036-classes-impls-associated-types.md)
would have to change.
Taking the type as an own parameter is the local, explicit spelling and keeps the sealed head.

A local data type is identified by its body and a `LocalAdtId`,
and is represented by `AdtRef::Local` ([ADR-0034](0034-canonical-type-language.md)).
Its parameters own local `TypeVarId`s, whose owner is a local entity.
Its constructors, header fields, and selectors are local entities of the same body.
The escape check rejects:

- a local data type in the type of the block's `in` expression;
- a closure that leaves the block with a local data type in its type;
- a local impl dictionary that leaves the block;
- a module-level declaration that mentions a local data type.

A local data type is never in an interface.
A change to it rechecks the body only.

### Representation, deriving, and interfaces

The representation is fixed by [ADR-0040](0040-representation-of-data-and-dictionaries.md):

- a closed one-constructor/one-field type is the field's word;
- an open type is always tagged;
- a closed multi-constructor type is tagged;
- a one-constructor/multi-field type is an untagged heap object;
- a nullary constructor is a singleton.

Deriving is fixed by [ADR-0039](0039-deriving-equality-ordering-and-show.md).
The clause follows the last constructor and names the derived impls.
It is part of the data surface, not a member of the type.

The interface of a data type contains:

- its name and module identity;
- its parameter list: names, kinds, and `TypeVarId`s;
- its visibility;
- its header fields: names, types, visibility, and doc comments for the IDE;
- its public constructors in declaration order: names, own fields, labels, field types,
  and the primary flag;
  each constructor's fields are in full field order;
- its type pattern, when a single private constructor exposes one:
  the type's name and the constructor's full field list;
- its open flag;
- its public total labels: header fields and repeated labels whose fields are visible;
- its attributes.

It does not contain a private constructor's own name, or the fields and labels that only a private
constructor in a multi-constructor type declares.
The interface is built from the data surface and never reads a body.

A constructor's identity is its parent data type plus its name and disambiguator:
reordering constructors does not change it, and renaming one does.
A type pattern is a generated pattern entity with identity `(data, type)`;
it is not a value and not a constructor.
A header selector is a declared data-level entity.
A repeated total label's selector is a generated entity with identity `(data, label)`.
A constructor's own field is an entity of its constructor.
A total selector and a constructor share the type's value namespace and may not have the same spelling.
The exact locators are [ADR-0038](0038-identity-interfaces-incrementality.md).

## Positive Consequences

- Both total-label forms are available:
  a header gives one entity and one doc comment,
  and the repeated form follows the natural explicit constructor syntax.
- Total selectors are first-class in both forms, so `List::map(T::label, xs)` works.
- A local data type is ordinary except for escape and capture;
  the capture restriction keeps the sealed-head rule intact.
- Closed one-field wrappers are zero-cost, and open types have a stable representation.
- Exhaustiveness is a static error with a witness, and an empty match eliminates an empty type.
- The data interface is small: public constructors, header fields, total labels, and the open flag.

## Negative Consequences

- A repeated total label has several declarations, so the IDE must merge them;
  the header remains the recommended form when one declaration matters.
- An open one-field type is not zero-cost; the price is paid for adding a private constructor that
  is not covered by a type pattern, without recompiling clients.
- Pattern disambiguation by case is a documented Unicode limitation:
  a caseless name cannot be a constructor.
- Named calls and patterns are all-or-nothing, so a missing field is an error even if it is uninteresting;
  the author writes `_`.
- A public derived impl on an open type can expose private constructor names or order;
  that is a deliberate commitment and `private` is the escape.
  A single private constructor is shown through its public type pattern name.

## Links

- Builds on the type language of [ADR-0034](0034-canonical-type-language.md).
- Supplies the data interface and constructor identity to
  [ADR-0038](0038-identity-interfaces-incrementality.md).
- Supplies patterns and match compilation to [ADR-0040](0040-representation-of-data-and-dictionaries.md).
- Deriving is [ADR-0039](0039-deriving-equality-ordering-and-show.md).
- Classes, impls, and sealed heads are [ADR-0036](0036-classes-impls-associated-types.md).
- Goal resolution and dictionaries are [ADR-0037](0037-goal-resolution-and-dictionaries.md).
- The design is [`adts.md`](../design/adts.md).
- The first implementation touches [`mlkc-parser`](../../crates/mlkc-parser),
  [`mlkc-lower`](../../crates/mlkc-lower), [`mlkc-hir-def`](../../crates/mlkc-hir-def),
  [`mlkc-typeck`](../../crates/mlkc-typeck), and [`mlkc-mir-build`](../../crates/mlkc-mir-build).
