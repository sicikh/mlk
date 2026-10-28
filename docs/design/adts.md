# Algebraic data types: design notes

- Status: design notes.
  This is not an ADR: it is the material an ADR is to be written from ([ADR-0001](../adr/0001-adr-process.md)).
- Nothing here is normative until a record states it;
  syntax in the examples is a sketch for the grammar and parser ADRs to refine.
- This document is the companion of [`typeclasses.md`](typeclasses.md).
  It assumes the type language of that document (§3: lexical ground kinds, arity slots, aliases),
  and the deriving rules of §5.6.
  Where the two disagree, this document is the newer one and the disagreement is named.
- Vocabulary: [the glossary](../architecture/glossary.md).

## 1. Context

An algebraic data type is the nominal half of the type system:
a type is a name with a closed set of alternatives,
each alternative is a constructor,
and a constructor carries an ordered list of fields.

The language needs data types for the same reasons it needs type classes:
a program written without them is a program of builtin integers and strings.
The design has to fit the compiler architecture that is already fixed:

- an interface is a function of a module's own text and signatures,
  and a check reads only interfaces ([ADR-0016](../adr/0016-inter-module-resolution.md));
- a name is resolved locally, imports are named, and there are no glob imports
  ([ADR-0004](../adr/0004-module-system.md), [ADR-0032](../adr/0032-import-trees.md));
- a resolved type is a self-contained value compared structurally ([ADR-0017](../adr/0017-resolved-types.md));
- the unit of work is a body, the granularity is a module,
  and every pass is keyed by what it read ([ADR-0004](../adr/0004-module-system.md), [ADR-0008](../adr/0008-compiler-driver.md));
- a pass is pure, total, and deterministic ([ADR-0009](../adr/0009-pass-contract.md));
- a value is one tagged word, and there is no monomorphization ([ADR-0018](../adr/0018-values-as-words.md));
- a field read is `.`, a call is `->`, and a namespace is `::`
  ([ADR-0012](../adr/0012-split-the-dot-operator.md)).

Two properties are taken as requirements throughout, as they are for type classes:

- **A data declaration is surface.**
  Its parameters, constructors, field types, labels, and constructor visibility
  are in the interface;
  no pass needs a body to know what a data type is.
- **Adding a public constructor or a public field is a surface change.**
  It either makes previously exhaustive matches non-exhaustive,
  or it is a new name and a new selector.
  A private constructor is the escape from that rule:
  it is the module's own alternative,
  and it is what lets a published type change without recompiling its clients.

A note on words:

- a **data declaration** declares one nominal type;
- a **constructor** is a value of that type;
- a **variant** is one alternative of a sum;
- a **field** is one component of a constructor;
- a **label** is the name of a named field;
- a **header field** is a field declared once for the whole data type and inherited by every constructor;
- a **total label** is a label every value of the type has;
- the **primary constructor** is the constructor whose name is the data type's name;
- a **closed** data type has only constructors visible at the use site;
  an **open** data type has at least one constructor that is not visible there.

## 2. Goals and non-goals

Goals:

- ML-family sums and products: `data Expr = Var(String) | Bin(...)`,
  recursive types, pattern matching, and a readable `match … end`.
- One call syntax for functions and constructors:
  all arguments positional, or all named.
  The same choice for patterns: all fields positional, or all fields named.
- Case convention: a constructor begins with an uppercase letter, a value binding does not.
  Pattern disambiguation is lexical, not type-directed.
- Total labels declared lexically:
  a header field is a data-level label with a doc comment, go-to, and find references;
  a label repeated in every constructor is also total, but the header is the single-entity form.
- Private constructors, so a type can publish its name and its operations
  without publishing its representation.
- Local data, so a body can declare a nominal type for a local impl,
  with every feature of a module data type except escape.
- Deriving as an ordinary named impl, including on local data.
- Exhaustiveness as a static check, with a witness in the diagnostic;
  an empty match as the eliminator of an empty type.
- Cheap incremental behavior: a data declaration has a small interface,
  and the visibility of each constructor decides what a change invalidates.
- A single-constructor/single-field data type is a zero-cost wrapper:
  the type is nominal, the representation is the field's word.

Non-goals of the first version (each one is in §9):

- GADTs, existential fields, constructors with constraints, and refinement by pattern matching;
- strictness annotations, unboxed fields, and a distinct `newtype` declaration;
- row polymorphism, extensible variants, and polymorphic variants;
- or-patterns, guards, view patterns, pattern synonyms, active patterns, range patterns,
  and record-rest patterns;
- private fields (a field is as visible as its constructor, or as visible as the data for a header field);
- user-defined deriving, per-field deriving, and deriving for higher-kinded parameters;
- anonymous records and record literals;
- type families and the rest of the associated-type work of `typeclasses.md` §12;
- named parameters of functions (planned as a separate feature;
  this document only fixes the constructor side of the shared call syntax);
- dynamic dispatch.

## 3. Declarations

### 3.1 Forms

A data declaration has four forms.

The **short form** declares a data type with exactly one constructor,
and the constructor has the type's name:

```mlk
pub data Person(name : String, age : Int)
```

The fields are the primary constructor's own fields.
Because there is one constructor, every named field is a total label (§3.4);
a positional field has no label and is reachable only by a pattern.

The short form is sugar for the explicit form with one constructor:

```mlk
pub data Person = Person(name : String, age : Int)
```

The **explicit form** names every constructor:

```mlk
pub data Person = Person(name : String, age : Int)

pub data Expr =
    | Var(String)
    | Bin(lhs : Expr, op : BinOp, rhs : Expr)
    | Let(name : String, value : Expr, body : Expr)
```

The leading `|` after `=` is optional;
the examples write it when the declaration spans lines.

The **header form** declares fields common to every constructor,
then the constructors with their own fields:

```mlk
pub data Animal(name : String) =
    | Dog(age : Int)
    | Cat(lives : Int)
```

`name` is a header field: it is declared once,
it is a total label,
and every constructor has it as its first field.
`Dog` has the full fields `name, age`; `Cat` has `name, lives`.
A constructor with no own fields is a bare name and still has the header fields:

```mlk
pub data Animal(name : String) = Dog | Cat
```

Here `Dog` and `Cat` are each functions of `name`:
`Dog("Rex")`, `Cat("Tom")`.

A data declaration with no constructors is an **empty** type if it is not builtin:

```mlk
pub data Void
```

An empty type has no values.
A `#[builtin]` data declaration with no constructors is an **opaque** builtin type
(§3.7); the compiler knows its values, and no source does.

The full shape is:

```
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

`Fields` is a parenthesized field list.
A field list followed by `=` is a **header**;
a field list with no `=` is a **short-form constructor**;
the `=` alone introduces the explicit form with no header.
The parser has one token of lookahead after the field list and reads it accordingly.
`TypeParameters` is the `[ … ]` binder list of `typeclasses.md` §3.1.

The `deriving` clause is written after the last constructor (§5).
It is not a constructor: the parser reads it as a clause, not as a name in the sum.

### 3.2 Parameters and kinds

Every data parameter is an explicit binder with a lexical kind.
An omitted kind means `Type`:

```mlk
pub data Result[ok, err]                 // both parameters have kind Type
pub data Free[f : Type -> Type, a]       // a higher-kinded parameter
pub data Pair[a, b]                      // two parameters of kind Type
```

The kind of the data type is the curried kind of its parameters:

```
Result : Type -> Type -> Type
Free   : (Type -> Type) -> Type -> Type
```

There is no kind inference, no kind variable, and no defaulting other than `Type`;
this is the same rule as `typeclasses.md` §3.1.
A parameter list is mandatory when the data has parameters;
`data Result` is a nullary type, not a type with inferred parameters.

The parameter list is the owner of the data's `TypeVarId`s:
parameter `i` has the id `TypeVarId { owner: data, index: i }`
([ADR-0017](../adr/0017-resolved-types.md)).
A constructor's field types refer to those ids, not to fresh variables.
This is what lets a derived impl use the data's parameters without renaming them
(`typeclasses.md` §5.6).

A parameter may be unused:

```mlk
pub data Phantom[a] = Phantom
```

It is a phantom parameter, and no warning is reported:
it is the ordinary way to carry a type-level tag.

A data parameter has kind `Type`, an arrow, or a ground kind built from them.
It may not have a kind variable (kind polymorphism is deferred, §9).
A parameter's kind is written only in the data's parameter list;
a field type is checked against `Type` bottom-up:

```mlk
pub data Wrap[f : Type -> Type, a] = Wrap(f[a])   // f[a] : Type
// pub data Bad[f : Type -> Type] = Bad(f)       // f : Type -> Type, not Type: an error
```

No constructor may constrain its parameters.
There is no `data Eq[a] => …`, no existential `data Box = forall a. Box(a)`,
and no GADT return type; those are a different feature (§9).

### 3.3 Constructors

A constructor is a value in the namespace of its data type.
For a data type `T`, the constructors are `T::Ctor`, `T::Other`, and so on:

```mlk
Expr::Var("x")
Expr::Bin(lhs, BinOp::Add, rhs)
```

A constructor whose name is the data type's name is the **primary constructor**.
It is also a bare value name of the enclosing module,
so the short form reads as a record:

```mlk
pub data Person(name : String, age : Int)

Person("Ada", 30)          // the primary constructor
p.name                     // a field read, §4.2
```

The primary constructor is still `Person::Person` as a path;
the bare name is the ordinary spelling.
It is the one exception to "constructors live under the type's namespace",
and it exists because a record-like type has one constructor and no ambiguity.

#### Names and the case convention

A constructor name begins with an uppercase letter.
A value binding name begins with a lowercase letter or with a letter that has no case.
The rule is lexical: the parser and the resolver tell a constructor pattern from a binding
without looking at a type.

- `Nil`, `Cons`, `Some`, `MkEmail` are constructor names.
- `nil`, `cons`, `some`, `mk-email` are value names.
- A qualified path `T::Ctor` is a constructor path; its last segment is a constructor name.
- A call-shaped pattern `Ctor(p, …)` has an uppercase constructor name;
  a lowercase call-shaped pattern is an error, because a binding cannot be called.
- A constructor alias in a `use` declaration must be uppercase;
  a lowercase alias is a value alias and cannot be used as a constructor pattern.

The rule applies to every value name:
a function, a constant, a parameter, a `let` binding, and a pattern binding.
Field labels are not value names; they may have any case,
and a named argument's label is a field label.

The convention has a Unicode cost:
a name whose first cased letter is uppercase is a constructor name;
a name in a caseless script cannot be a constructor.
A type may have a caseless name, but its primary constructor would be caseless and invalid;
such a type uses an explicit constructor with a cased name.
This is a deliberate trade:
the case rule makes patterns lexical and cheap,
and the scripts that have no case are not a target of the first version.

A constructor name and a value name cannot have the same spelling:
constructors are uppercase, value names are not.
The primary constructor is the only constructor also in the module's value namespace;
a value declaration that tries an uppercase name is a case error.

#### Own fields and the full field list

A constructor's **own fields** are the fields written in its own parentheses.
The **header fields** of the data type are declared once and are implicit in every constructor.
The **full field list** of a constructor is the header fields followed by its own fields.

```mlk
pub data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)

// Dog's full fields:  name, age
// Cat's full fields:  name, lives
```

The full field list is the constructor's arity:
a call or a pattern supplies exactly those fields, in that order when positional (§4.1, §4.3).

A constructor's own field may not reuse a header label:
the header is the declaration of that field, and a duplicate is an error.

A constructor with no own fields is written as a bare name:

```mlk
pub data Animal(name : String) = Dog | Cat
```

`Dog` and `Cat` have one field each, the header field `name`;
they are functions of that field, not nullary values.
A constructor with no header fields and no own fields is nullary:

```mlk
pub data Bool2 = Off | On
```

A constructor with two or more full fields must name every field.
Header fields always have names; therefore a constructor with any header field
must name every one of its own fields.
A constructor with no header fields and exactly one own field may write that field positionally;
a constructor with no header fields and several own fields names all of them.
A short form with a single positional field is the one positional record-like case;
it has no label and no `.field` access.

#### Constructor values

A constructor has an exact arity.
It is a value of a function type of that arity,
and a call supplies all the fields:

```mlk
Expr::Bin(l, op, r)        // three arguments, in declaration order
// Expr::Bin(l, op)        // an arity error: constructors are not curried
```

A nullary constructor is a value, not a function:
`Off` is a value of `Bool2`, and `Off()` is not a call.
A constructor value can be passed to a higher-order function:

```mlk
map(Option::Some, xs)      // `Some` is a one-argument function
```

A constructor's type is the data's parameters, then the full field types, then the data:

```mlk
// data Result[ok, err] = Ok(ok) | Err(err)
Ok  : forall ok err. ok -> Result[ok, err]
Err : forall ok err. err -> Result[ok, err]
```

The `forall` is implicit: a constructor is polymorphic over the data's parameters,
and a use instantiates them like any other polymorphic value.
The constructor entity owns no type parameters of its own;
its parameters are the data's `TypeVarId`s.

#### Private constructors

A constructor may be marked `private`:

```mlk
pub data Email = private MkEmail(String)
```

The type is public; the constructor is visible only in the module that declares the data.
Outside, `Email::MkEmail` does not resolve,
and the type is **open**: a match on it cannot be exhaustive without a wildcard (§4.4).
Inside the module, the constructor is ordinary:
it can be called, matched, and used by a derived impl.

A private constructor is the only visibility modifier a constructor has.
A public data's constructors are public by default;
a private data's constructors are private with the data.
`pub` is not written on a constructor:
a constructor cannot be more visible than its data.
`private` on a constructor of a private data is redundant and warns.

The short form's constructor has the data's visibility and cannot be marked `private`;
a private primary constructor is written in the explicit form:

```mlk
pub data Email = private Email(value : String)
```

### 3.4 Fields and total labels

A **header field** is declared once, in the data header,
and is inherited by every constructor:

```mlk
pub data Animal(name : String) =
    | Dog(age : Int)
    | Cat(lives : Int)
```

`name` is a total label: every value of `Animal` has it.
The header field is a data-level declaration:
it has a doc comment, go-to, find references, and a selector `Animal::name`.
It is the canonical way to declare a total label.

A **constructor field** is declared in one constructor's own field list:

```mlk
pub data Animal = Dog(name : String, age : Int) | Cat(name : String, lives : Int)
```

Here `name` is declared twice, in two constructors.
A label declared in every constructor with the same type is also total;
totality is a property of the declarations, and the compiler checks that
their field types agree.
`Animal::name` exists, and `.name` is total.
The two declarations are the label's source;
the header form gives the label one declaration and one doc comment.

The rule for totality is lexical:

- a header field is total;
- a constructor field is total if the same label is declared in every constructor
  and its field types are equal after substituting the data's parameters;
- otherwise the label is not total.

A total label has two forms:

- a field read `value.label`;
- a selector function `T::label : T[params] -> FieldType`.

Both are total: there is no runtime check and no failure.
A label that is not total has neither form;
`value.label` is an error that names the constructors that lack the field
and suggests `match`.

```mlk
pub data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)

fun name-of(animal : Animal) : String = animal.name       // total: the header field
// animal.age                                             // not total: `Cat` has no `age`
```

A label declared in only one constructor is not total:

```mlk
pub data Value = IntValue(value : Int) | TextValue(value : String)
// value is not total: Int vs String
// Value::value does not exist
```

A label declared in every constructor with the same type is total even without a header:

```mlk
pub data Animal = Dog(name : String, age : Int) | Cat(name : String, lives : Int)
// name is total; age and lives are not
```

The header is preferred when the label needs a single doc comment or a stable position;
the repeated form is what the explicit constructor syntax naturally gives.

#### Visibility of labels

A header field is as visible as the data type.
A constructor field is as visible as its constructor.
A total label from repeated constructor fields is public only if every constructor is public
and every field is public;
a private constructor's field is private, so a repeated label stops being public outside the module.
A header field is public with a public data even when a constructor is private:
the author declared the field at the data level,
and the private constructor's header field is the same field.

This is the abstraction tool:

```mlk
pub data Email(value : String) = private MkEmail

pub fun email(value : String) : Option[Email] =
    if valid(value) then Option::Some(MkEmail(value)) else Option::None
```

`Email::value` is public and total; `MkEmail` is private.
A client can read the address, but cannot construct or match one.
Inside the module, `MkEmail(value)` is ordinary;
outside, the only way to obtain an `Email` is `email` or another public function.

Without the header, a private constructor's field is private:

```mlk
pub data Email = private MkEmail(value : String)
// Email::value does not exist outside the module
```

Inside the module, `Email::value` is total because there is one constructor;
outside, the type is open and the label is not public.

#### Field types

A field's type may mention:

- the data's parameters;
- other data types and aliases;
- function types and applications;
- an associated-type projection that is canonical at the declaration
  (`Index::Output[List[Int], Int]`), subject to the normalization rules of `typeclasses.md` §3.4.

It may not mention a local type unless the data itself is local (§3.8),
and it may not mention an opaque result type (`impl …`), because nested opaque types are deferred
(`typeclasses.md` §12).
A field type is interface content, so it may not contain the inference placeholder `?`
(`typeclasses.md` §3.6).
It must have kind `Type`, so a trailing `_` slot is a kind error:
`_` leaves an arrow, and a field is not a type-level function.

Fields are strict: every field expression is evaluated before the constructor value exists (§4.6).
There is no `!` annotation and no lazy field.
There are no private fields in v1:
a field is as visible as its constructor, or as visible as the data for a header field.

### 3.5 Recursion and mutual recursion

A data type may refer to itself:

```mlk
pub data List[a] = Nil | Cons(head : a, tail : List[a])
```

Data declarations in one module are mutually recursive and may be written in any order;
a forward reference is ordinary:

```mlk
pub data Expr = Lit(Int) | Call(name : String, args : List[Expr])

pub data List[a] = Nil | Cons(head : a, tail : List[a])
```

The module's item tree is a set of declarations, not a sequence of definitions;
the resolver and the checker see all of them before checking a body.
This is the same rule functions already follow.

Recursion goes through a data type, not through a type alias.
Aliases are non-recursive (`typeclasses.md` §3.5);
a cycle of aliases is an error.
A data type may refer to an alias that refers back to the data type;
the alias graph is acyclic, and the data is the nominal knot:

```mlk
type Children = List[Node]
pub data Node = Node(children : Children)   // recursive, through an alias
```

An alias is transparent and has no constructors of its own:
`type P = Person` does not create a `P` constructor, and a pattern writes `Person`
or the imported constructor.
A field read on a value of type `P` still works: the receiver's type is normalized
before the label is looked up (§4.2).

There is no positivity check.
A recursive field may be a function (`data Bad = Bad(Bad -> Int)`);
the language has no logical inconsistency to protect,
and a value of such a type is a function, not an infinite tree.
Recursive values are finite unless the program diverges;
there is no lazy field and no cyclic value constructor.

Mutual recursion of data types is allowed in v1.
If it turns out to complicate the interface or the checker,
it is the first thing to restrict;
the syntax does not distinguish it.

### 3.6 Visibility and abstraction

A data type is `pub` or module-private, like any item.
Its constructors are as visible as the type, unless a constructor is `private`.
The combinations are:

| data       | constructor | visible outside the module    |
| ---------- | ----------- | ----------------------------- |
| `pub data` | default     | the type and the constructor  |
| `pub data` | `private`   | the type, not the constructor |
| `data`     | default     | neither                       |
| `data`     | `private`   | neither (redundant, warns)    |

A `pub data` with at least one `private` constructor is **open** outside its module.
An open type can still be used, passed, stored, and matched on its public constructors;
a match must have a wildcard for the hidden alternatives.
Inside the module, the type is closed: every constructor is visible.

The interface of an open data type contains:

- the type's name, parameters, and kinds;
- the public constructors, their own fields, and their labels;
- an **open** flag, so a client knows that the constructor set is not complete;
- the public total labels: header fields and any repeated label whose fields are public.

It does not contain private constructor names, private own fields, or their types.
A client's IDE completion shows the public constructors and says that the type is open;
it does not list what it cannot see.

A private constructor does not make the type's public derived impls private.
A public derived `Show` on an open type can print a private constructor's name,
and a public derived `Ord` can order by a private representation.
That is a deliberate public commitment, not an accident;
§5 says when to lower a derive to `private`.

A public data type may have no public constructors at all:

```mlk
pub data Handle = private Handle(Int)
```

Such a type is opaque outside its module: it can be named, passed, and stored,
but no value can be constructed or matched by a client.
This is the ordinary way to publish an abstract type without a separate `newtype` or `opaque` keyword.

There are no private fields in v1.
A field is as visible as its constructor,
or, for a header field, as visible as the data type.
If private fields are added later, they are a separate decision.

### 3.7 Builtins and the prelude

The primitive types are `#[builtin] pub data` declarations with no constructors:

```mlk
#[builtin]
pub data Int

#[builtin]
pub data String

#[builtin]
pub data Unit

#[builtin]
pub data Bool
```

Their values are written by literals:
`1`, `"text"`, `()`, `true`, and `false`.
`Int` and `String` have infinitely many values;
`Bool` has exactly two, and `true` and `false` are its exhaustive patterns;
`Unit` has one value.
The compiler knows these sets; a user declaration cannot carry `#[builtin]`
(`typeclasses.md` §3.5 reserves the marker).

The ordinary prelude data types are declared in the library, not built in:

```mlk
pub data Option[a] = None | Some(a)
pub data Result[ok, err] = Ok(ok) | Err(err)
pub data List[a] = Nil | Cons(head : a, tail : List[a])
pub data Ordering = Less | Equal | Greater
```

Their constructors are imported explicitly, like any others:

```mlk
use Option::{None, Some}
use Result::{Err, Ok}
use List::{Cons, Nil}
use Ordering::{Equal, Greater, Less}
```

The prelude module may re-export the common constructors,
because a prelude re-export is a named import, not a glob (`typeclasses.md` §13, ADR-0011).
A module's own constructor shadows a prelude one by the ordinary shadowing rules.

The name of the builtin string type is `String` everywhere.
The earlier `Str` spelling is retired;
`typeclasses.md` uses `String` as well.

`Ordering` is an ordinary data type with three nullary constructors, not a builtin.
`List` is an ordinary recursive data type;
its `head` field is not total, so there is no `List::head` selector (§4.2).

### 3.8 Local data

A `local` block may declare a data type:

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

The block's items are written between `local` and `in`;
the expression after `in` is the body.
The single-item form is the same block with one item:

```mlk
local data Box = Box(String) in
...
```

A local data type is nominal and local to the block.
It is visible in the block's items and in the `in` expression,
and it is not visible outside the block.
Its constructors are visible in the same scope.
It has every feature of a module data type:

- parameters, kinds, and higher-kinded parameters;
- recursion and mutual recursion;
- the short, explicit, and header forms;
- header fields and total labels;
- private constructors;
- an empty form;
- a deriving clause, whose derived impls are local impls in the same block (§5.7).

The only difference from a module data type is escape:
a local type cannot leave the block.

A local data type may not be `pub`:
a local item is not a module item, and there is no interface for it.
`private` on a local constructor is redundant and warns.

A local data type's field types may mention its own parameters and module-level types;
they may not mention a type parameter of the enclosing function.
Such a field would make the local data capture the function's parameter,
and a local impl over that data would capture it too,
which the sealed-head rule of `typeclasses.md` §9 forbids.
A local data type that needs the function's type takes it as a parameter of its own.
This is the one scoping restriction that distinguishes local data from module data;
it is a consequence of the local impl rule, not a separate feature.

The identity of a local data type is a local entity:
a `LocalAdtId` owned by the body, not a `EntityLoc<AdtLoc>`.
The exact representation is an ADR-0017 amendment (§6.2);
the design requires that the type be nameable only inside its body.
A local data type with parameters owns local `TypeVarId`s;
the owner of a `TypeVarId` is then a local entity, not a module entity.
That is an extension of the owner type of ADR-0017.

The escape check:

- the type of the block's `in` expression may not mention a local data type;
- a closure created in the block and returned or stored outside
  may not have a local data type in its type;
- a local impl's dictionary may not escape the block;
  a constrained function is not a value, so a call inside the block is the only use
  (`typeclasses.md` §8.2);
- a module-level declaration may not mention a local data type;
  the resolver cannot name it, and the checker rejects it if it is reached by inference.

The escape check is a type-level check on the block's result and on every value that leaves it.
It is the same shape as the check that keeps an opaque result type from leaking
(`typeclasses.md` §10.2), and it is part of checking the body.

### 3.9 The newtype pattern and representation erasure

A single-constructor/single-field data type is the language's newtype pattern.
It is nominal in the type system and zero-cost in the representation.

```mlk
pub data WrapperPos(Int)                          // one positional field
pub data WrapperNamed(value : Int)                // one named field
pub data WrapperExplicit = WrapperExplicit(Int)   // the same, explicitly
pub data WrapperHeader(value : Int) = WrapperHeader   // the same, with a header
```

Each declares a type with exactly one constructor and exactly one field.
The positional forms have no `.field` and are inspected by a pattern;
the named and header forms have `.value`.
All four are erased.
The type is distinct from `Int`: `WrapperNamed` is not `Int`,
there is no implicit coercion, and a `WrapperNamed` is constructed by `WrapperNamed(1)`
and inspected by `WrapperNamed(x)` or `.value`.
At runtime the constructor is the field's word:
there is no tag and no allocation,
and a pattern is the identity.
The type system never erases the nominal type;
only the representation is erased.

The general representation rule is:

- zero constructors: no values;
- one constructor, zero fields: a singleton; no tag, no allocation;
- one constructor, one field: the field's word; no tag, no allocation;
- one constructor, several fields: a heap object with the fields; no tag;
- several constructors: a tagged heap object (or a tagged immediate for nullary constructors).

A `newtype` keyword is not required for the representation:
any data type with one constructor and one field is a zero-cost wrapper,
whether its field is named, positional, header, private, or public.
A distinct `newtype` declaration is deferred (§9);
it could enforce the shape and document intent, but it would not change the type system
or the representation.
A `newtype` declaration might later enable deriving by delegation
(`Eq`/`Ord`/`Show` of the field rather than the constructor),
which a structural `data` derive does not do; that is a separate question.

A private constructor makes the wrapper an abstract zero-cost type:

```mlk
pub data Email(value : String) = private MkEmail
```

`Email::value` is public; `MkEmail` is private; the representation is the string's word.
This is the abstraction tool of §3.6 without a runtime box.

What erasure does not mean:

- `WrapperNamed` and `Int` are not interchangeable in the type system;
- a function expecting `Int` does not accept a `WrapperNamed`;
- `Eq[WrapperNamed]`, `Ord[WrapperNamed]`, and `Show[WrapperNamed]` are dictionaries of
  `WrapperNamed`, not of `Int`;
- a pattern match on `WrapperNamed` does not test a tag; it is an irrefutable binding;
- debug information may still name `WrapperNamed`; only the runtime word is the field's.

What erasure does mean for the optimizer:

- `WrapperNamed(1)` and `1` are the same word;
- `WrapperNamed(x)` and `x` are the same word;
- `.value` and `WrapperNamed::value` are the identity;
- a `List[WrapperNamed]` and a `List[Int]` have the same runtime representation,
  while the type system keeps them apart;
- a `WrapperNamed` can be passed through a generic function as one word.

If the language later adds a `newtype` keyword, the guarantee above can be its contract;
for v1 the guarantee is attached to the shape, not to a keyword.
Whether the guarantee is a language guarantee or only an optimizer's choice
is Q13 in §8.

## 4. Construction, field access, and pattern matching

### 4.1 Construction

A constructor call is a value call.
It uses the same argument syntax as a function call:

```mlk
Person("Ada", 30)                     // all positional
Person(name = "Ada", age = 30)        // all named
Animal::Dog("Rex", 3)                 // header name, own age
Animal::Dog(name = "Rex", age = 3)    // the same, named
```

A call is either all positional or all named; mixing is an error.
A positional call supplies the full fields in declaration order.
A named call supplies every full field by label, in any order;
each label is written once, and a missing, unknown, or duplicate label is an error.
There are no default arguments in v1, so a named call must fill every field.

The full field order is the header fields first, then the constructor's own fields:

```mlk
pub data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)

Animal::Dog("Rex", 3)                 // name, age
Animal::Dog(age = 3, name = "Rex")    // named, any order
```

A constructor with a single positional field can only be called positionally:

```mlk
pub data Wrapper(Int)
Wrapper(1)                            // the only form
// Wrapper(value = 1)                 // there is no label
```

A constructor with a single named field can be called either way:

```mlk
pub data Wrapper(value : Int)
Wrapper(1)
Wrapper(value = 1)
```

A nullary constructor is a value, not a call:

```mlk
Color::Red
None
```

A constructor is not partially applicable.
`Expr::Bin(l, op)` is an arity error;
if a function of two arguments is wanted, write `fn(l, r) => Expr::Bin(l, op, r)`.
A constructor is a value, so it can be passed where a function of its arity is expected:

```mlk
map(Option::Some, xs)             // Some : a -> Option[a]
fold(Expr::Bin, ...)              // a three-argument function value
```

A constructor call's type arguments are the data's parameters.
A call may pin them with the `[]` list of the call syntax if the type language permits it:

```mlk
Option::Some[Int](1)
```

The type parameters are the data's, not fresh ones;
`Some[Int](1)` is `Some` at `a = Int`, not a new polymorphic value.

The named-argument syntax is shared with functions, which are planned to grow named parameters
as a separate feature.
For a function, the label of a named argument is the parameter's binding name;
a parameter whose pattern is not a simple binding has no label for a named call.
The ADT document only fixes the constructor side; the function side is designed with that feature.

The order of evaluation is left to right, as for any call;
a field expression is evaluated before the constructor value is created.

### 4.2 Field access and total labels

A field is read with `.`:

```mlk
person.name
animal.name
```

The receiver's type decides which data type the label belongs to;
the label is then looked up in that data type.
The receiver's type is normalized first, so an alias to a data type reads its labels;
a selector is named by the data type, not by an alias.
This is a type-checking question, not a name-resolution one,
as [ADR-0012](../adr/0012-split-the-dot-operator.md) requires.

A total label has two forms:

- a field read `value.label`;
- a selector function `T::label : T[params] -> FieldType`.

A label is total when it is a header field,
or when the same label is declared in every constructor with the same type (§3.4).
Both forms are total: there is no runtime check and no failure.
A label that is not total has neither form;
`value.label` is an error that names the constructors that lack the field
and suggests `match`.

```mlk
pub data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)

fun name-of(animal : Animal) : String = animal.name       // the header field
// animal.age                                             // not total: `Cat` has no `age`
```

A single-constructor data type has every named field total:

```mlk
pub data Person(name : String, age : Int)

fun name-of(person : Person) : String = person.name
fun ages(people : List[Person]) : List[Int] = List::map(Person::age, people)
```

A label declared in only one constructor of a sum is not total:

```mlk
pub data Animal = Dog(name : String, age : Int) | Cat(name : String, lives : Int)
// name is total: both constructors declare it with type String
// age and lives are not total
```

A label declared in every constructor is total without a header;
the header is preferred when the label needs one doc comment and one declaration:

```mlk
pub data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)
// the same total `name`, declared once
```

A label with the same name but different types across constructors is not total:

```mlk
pub data Value = IntValue(value : Int) | TextValue(value : String)
// value is not total: Int vs String
// Value::value does not exist
```

#### Visibility and abstraction

A header field is as visible as the data type.
A constructor field is as visible as its constructor.
A total label from repeated constructor fields is public only if every constructor
and every field is public; a private constructor's field is private,
so the repeated label is not public outside the module.
Inside the module, the repeated label is total.

A header field on a public data is public even when a constructor is private:

```mlk
pub data Email(value : String) = private MkEmail

fun read(address : Email) : String = address.value
// a client can read `value`, but cannot construct or match `MkEmail`
```

This is the way to publish a total read-only view of an abstract type.
Without the header, a private constructor's own field is private:

```mlk
pub data Email = private MkEmail(value : String)
// Email::value does not exist outside the module
```

A private data type has no public selectors outside;
inside, its labels follow the same rules.

A public data type with a private constructor and no public total label
has no `.field` access outside; the client calls a public function.
A public data type with a private constructor and a header field
has the header label public; that is the author's choice.

#### Selectors

The selector `T::label` is a value in the type's namespace.
For a header field it is a declared data-level entity;
for a repeated constructor field it is generated from the total label.
It is a first-class function:

```mlk
List::map(Person::name, people)
people->List::map(Animal::name)
```

The selector's type parameters are the data's parameters;
a use instantiates them like any polymorphic function.
A total selector is imported like any value: `use Person::name`.

A field read on a type parameter is not a data field read:
a type parameter has no labels.
A class can declare an associated type or a function that plays that role
(`typeclasses.md` §4).
A field read on an opaque result type (`impl …`) is an error,
because the hidden type is not known (`typeclasses.md` §10.2).

Whether every total selector is a first-class value, and whether a generated
repeated label has an entity of its own, is Q8 in §8.

### 4.3 Patterns

A `match` is an expression:

```mlk
match value with
| Expr::Var(name) => name
| Expr::Bin(lhs, op, rhs) => ...
| Expr::Let(name, value, body) => ...
end
```

The leading `|` is optional for the first arm and required between arms;
`end` is required, and it closes the match.
The scrutinee is evaluated once;
the arms are tried in order, and the first matching arm is selected.
Every arm is an expression, and all arms have one type.
There is no fallthrough and no implicit conversion.

A match may have no arms:

```mlk
fun absurd[a](value : Void) : a =
    match value with
    end
```

An empty match is the eliminator of an empty type (§4.4).

The patterns of v1 are:

- `_`, the wildcard;
- a binding name, which binds the scrutinee;
- a literal pattern (`0`, `"x"`, `true`, `false`);
- a constructor pattern, `Ctor(p1, …, pn)` or `Ctor(field = p1, …)`;
- a parenthesized pattern, `(p)`, for grouping.

A constructor pattern's path may be qualified or imported:

```mlk
Expr::Bin(l, op, r)
Bin(l, op, r)                 // after `use Expr::Bin`
```

A constructor pattern uses the full field list of the constructor (§3.3):
the header fields first, then the own fields.
It is either all positional or all named; mixing is an error.
A positional pattern supplies every field in order.
A named pattern supplies every field by label, in any order;
each label is written once, and a missing, unknown, or duplicate label is an error.
A field that is not interesting is written `_`:

```mlk
match animal with
| Animal::Dog(name, age) => ...
| Animal::Cat(name, lives) => ...
end

match animal with
| Animal::Dog(name = n, age = _) => n
| Animal::Cat(name = n, lives = _) => n
end
```

A constructor with a single positional field has no labels and only a positional pattern;
a constructor with a single named field has both.
A nullary constructor is a bare path, not `Ctor()`.

Nested patterns are ordinary:

```mlk
match xs with
| List::Cons(x, List::Cons(y, rest)) => ...
| List::Cons(x, List::Nil) => ...
| List::Nil => ...
end
```

#### Case convention and bindings

A constructor name begins with an uppercase letter; a binding name begins with
a lowercase letter or with a letter that has no case (§3.3).
A qualified path `T::Ctor` is a constructor path.
A bare uppercase name in a pattern is a constructor pattern;
a bare lowercase or caseless name is a binding.
A call-shaped pattern has an uppercase constructor name; a lowercase call-shaped pattern is an error.

A pattern binding is an ordinary lexical binding:
it shadows an outer binding of the same name,
and two bindings of the same name in one pattern are an error.
A binding may not use an uppercase name, because an uppercase name is a constructor
(or a type, in type position); a constructor and a binding cannot collide.

A constructor alias in a `use` declaration must be uppercase;
a lowercase alias of a constructor is a value alias and is not usable as a constructor pattern.

#### Irrefutable patterns

A match arm may be refutable; the match as a whole must be exhaustive (§4.4).
A `let`, a function parameter, and a lambda parameter take only **irrefutable** patterns:

```mlk
let Person(name, age) = person in ...       // a single-constructor type: irrefutable
fun greet(Person(name, age)) = ...          // the same
// let Some(x) = optional in ...            // refutable: an error, use `match`
```

A pattern is irrefutable when it is a wildcard, a binding,
or a constructor pattern of a closed data type with exactly one constructor
and irrefutable fields.
An open data type has more than one alternative even when only one is visible,
so a constructor pattern of an open type is refutable.
The checker reports a refutable `let` or parameter pattern with the span of the pattern
and a suggestion to use `match`.

The v1 patterns deliberately omit:

- or-patterns (`p | q`), which would collide with the arm separator;
- guards (`| p if cond => …`);
- `as`-patterns (`p as x`);
- range patterns (`0..10`);
- record-rest patterns (`Ctor(name, ..)`);
- omitted fields in a named pattern (write `_` instead);
- view patterns and active patterns;
- pattern synonyms.

Each is a separate feature; the first version's pattern language is the smallest one
that makes sums and products usable.

### 4.4 Exhaustiveness and redundancy

A match is checked for exhaustiveness against the scrutinee's data type.
The check is a standard usefulness analysis over the pattern matrix
(a Maranget-style algorithm), extended with the open/closed distinction.

The constructor set of a data type at a use site is:

- **closed** if every constructor is visible there:
  a public type with no private constructors, or any data type inside its own module;
- **open** if at least one constructor is not visible:
  a public type with a private constructor, seen from another module.

For a closed data type, a match is exhaustive when every constructor is covered.
An empty closed data type has no constructors to cover:
the empty match is exhaustive, and it is the canonical eliminator.
For an open data type, a wildcard is necessary:
the hidden constructors are not nameable, so no set of public constructor patterns can cover them.
The diagnostic says that the type is open and that a `_` arm is required;
it does not list the hidden constructors.

A data type with no visible constructors (all private) is open outside its module,
and the only exhaustive match there is a wildcard.
Inside the module, the constructors are visible and the match is closed;
a private data type is not nameable outside, so the question does not arise there.

Literals are treated by their type:

- `Bool` has exactly two values, `true` and `false`;
  a match with both is exhaustive, and a third arm is redundant;
- `Int` and `String` have infinitely many values;
  a match requires a wildcard, and duplicate literal arms are redundant;
- `Unit` has one value; a wildcard is exhaustive.

A non-exhaustive match is an **error**.
The diagnostic carries a witness: a pattern that no arm covers,
written with visible constructors when there is one,
or the phrase "a value of a constructor not visible in this module" when the type is open.
A redundant arm is a **warning**:
the arm can never be selected because the arms before it cover it.
The warning names the covering arms.

An empty match is exhaustive only when the scrutinee's type is empty:
a closed data type with zero constructors, after aliases are normalized.
An empty match on a non-empty type is a non-exhaustive error;
on an open type it is a non-exhaustive error, because a hidden constructor may exist;
on a type variable or an opaque type it is a non-exhaustive error.
The type of an empty match is the expected type, or a fresh type variable when there is no expectation;
the term never produces a value.

A wildcard on an empty type is redundant:
the empty match is the only useful eliminator, so write `match value with end`
rather than `match value with | _ => ... end`.
A wildcard on a non-empty closed type is redundant after every constructor is covered;
a wildcard on an open type is reachable.

The check is per body.
It reads the data type's interface — its public constructors and its open flag —
and the interfaces of the field types it descends into.
A failed match still depends on those interfaces:
adding a constructor invalidates the body and rechecks the match.
The driver records the data type's interface as an input of the check (§6).

Adding a public constructor to a closed data type is a breaking change:
matches outside that were exhaustive become non-exhaustive,
and their modules recheck and report an error.
Adding a private constructor to a closed data type changes it to open;
clients recheck and may need a wildcard, once.
Adding another private constructor to an open data type changes no public interface,
and clients do not recheck.
This is the incremental argument for private constructors:
a published type with a private alternative can grow that alternative
without recompiling its clients.

A header label does not change exhaustiveness:
it is a field every constructor has, not a constructor alternative.

### 4.5 Typing

A constructor's type is the data's parameters, then the full field types, then the data:

```
C : forall p1 … pn. F1 -> … -> Fm -> T[p1, …, pn]
```

A positional constructor pattern supplies all full fields in order;
a named constructor pattern maps each label to its field.
The scrutinee type is checked against `T[args]`,
unified with the constructor's result,
and each subpattern is checked against the corresponding field type
after substituting the data's parameters.
A nullary constructor pattern unifies the scrutinee type with the data type.
A variable pattern binds the scrutinee type;
a wildcard binds nothing;
a literal pattern requires the scrutinee type to be the literal's type.

The checker does not refine types by patterns:
matching `Expr::Bin` does not give the scrutinee a type that only `Bin` has.
The data type's parameters are unified, but there is no GADT-style equality
and no existential field.
This keeps the checker simple and the `Ty` canonical.

A constructor pattern for a private constructor outside its module is a name-resolution error,
not a type error;
the path does not resolve.
A constructor pattern for a local data type outside its `local` block is the same.

The match's result type is the type of its arms.
The scrutinee's type and the arms' patterns are checked first;
each arm's body is checked against the expected type or unified with the other arms.
An empty match has the expected type or a fresh type variable;
on an empty scrutinee it is exhaustive, and MIR lowers it to an unreachable term.
A constructor or literal pattern on an opaque result type (`impl …`) is an error,
like a field read on one: the hidden type is not known (`typeclasses.md` §10.2).
A wildcard may bind the value.

A field read `value.label` requires the receiver's type to be a data type
with a total label visible at the site.
If the receiver's type is a type variable, the checker does not guess a data type from the label;
the diagnostic says that the receiver's type is not known and suggests an annotation.
This is the same rule as `typeclasses.md` §3.6 for inference:
a use site may solve a `?`, but a field label is not a type-level search.
A selector path `T::label` is checked like any other value path;
its type is `T[params] -> FieldType`.

A pattern binding's type is the part of the scrutinee's type it matches.
A duplicate binding in one pattern is an error.
A binding in a pattern shadows an outer binding;
the shadowing is ordinary and does not affect the data type's meaning.

### 4.6 Evaluation and representation

Fields are strict.
A constructor call evaluates its arguments left to right, then creates the value.
A nullary constructor is a value; there is no allocation per use
(the implementation may use an immediate or a singleton).

A data value is a heap object with a constructor tag and one slot per field,
or an immediate/singleton for a constructor with no fields.
The exact layout is the business of the back end
([ADR-0018](../adr/0018-values-as-words.md), [ADR-0019](../adr/0019-mir.md));
the language exposes no layout and no unboxing.
A single-field data type is a nominal type like any other;
its representation is the field's word (§3.9);
an optimizer may unbox it, but no program can observe that.

A pattern match compiles to a tag switch and field reads.
The compiler knows the visible constructor set and the open flag;
an open match has a default arm for hidden tags.
A single-constructor match needs no tag;
a single-field pattern is the identity.
There is no runtime type test beyond the constructor tag,
and no dictionary or type argument is needed to match:
the data type is uniform and the fields are words.

There is no monomorphization.
A generic function that constructs or matches a data type is compiled once;
the constructor tag and the fields are the same for every instantiation.
A local data type has the same representation as a module data type.

## 5. Deriving

`typeclasses.md` §5.6 defines derived impls:
an ordinary named impl, generated from the data's constructors and fields,
checked in the data's module, with a context that is one binder per data parameter
plus the per-type binders the deriving clause writes.
This section fixes the ADT-specific part: where the clause is written,
what it looks like, and what it means for visibility and abstraction.

### 5.1 Placement and syntax

The clause follows the last constructor:

```mlk
pub data Color = Red | Green | Blue
    deriving color-eq : Eq, color-ord : Ord, private color-show : Show
```

Each entry is:

```
['private'] name ':' Class ['{' binders '}']
```

- `name` is the derived impl's name; every impl is named (`typeclasses.md` §5.1).
- `Class` is a path to a class; the class must be in the compiler's derivable set.
- `private` lowers the impl's visibility below the data's.
  There is no `pub` on a derive: a derive cannot be more visible than its data.
- the optional `{}` block adds per-type context binders,
  matched by a field type's normal form (`typeclasses.md` §5.6).
  Omitted binders are searched in the data's module.

The data's own parameters supply the implicit context binders:
`data Box[a](value : a) deriving show-box : Show` generates
`show-box{show-a : Show[a]} : Show[Box[a]]`.
The clause's explicit binders come after the parameter binders,
in the order written.
This refines `typeclasses.md` §5.6 in one point:
a phantom parameter occurs in no field and needs no dictionary,
so the implicit context has a binder only for a parameter
that occurs in some field's normal form.
The unused-binder warning then applies to explicit per-type binders only.

A deriving clause is part of the data declaration's surface.
It names impls, and those impls are entries in the module's impl table;
they are not members of the data type.
A class with an associated type is not derivable in v1.
A class with more than one parameter is not derivable in v1.
A class the compiler does not know how to derive is an error,
and the data declaration does not get a partial derive.

The deriving clause is written once per data declaration.
A second clause, or a `deriving` on a non-data item, is a syntax error.
`deriving` is a contextual keyword, read as the clause only after the constructors of a data;
it is not reserved outside that position.

A local data type derives too (§5.7).

### 5.2 What the generated impl may see

A derived impl is generated in the data's module and checked there.
It sees every constructor, including private ones.
Its body is structural:

- a single-constructor data type is matched by its constructor;
- a sum is matched constructor by constructor;
- a field is read by its label when the label is total,
  and by the constructor pattern otherwise;
- a recursive field uses the impl being derived (`typeclasses.md` §5.6);
- a field of a parameter type uses the generated parameter binder;
- a field of a concrete type uses a per-type binder if the clause wrote one,
  and the module's search otherwise.

A header field is always total; the generated body can read it with `.label`.
A constructor's own field is read through the constructor pattern,
unless the label is repeated in every constructor and is total.

The generated body is not in the interface.
The interface of a public derived impl contains its head, its context, and its visibility,
exactly as for a hand-written impl;
changing a constructor changes the generated body but not the impl's interface,
unless the context or the head changes.

### 5.3 Visibility and abstraction

A derived impl's default visibility is the data's.
`private` lowers it to the module's own;
that is the only modifier.

A public derive on a public type is a public commitment.
For a type with private constructors, a public derive can expose behavior that the
constructors hide:

- `Eq` exposes equality; usually acceptable, but a representation change changes equality;
- `Ord` exposes an order; if the order is an implementation detail, use `private`
  or a hand-written impl;
- `Show` exposes constructor names and field values; if the representation is private,
  make the derive `private` or write a `Show` that prints only the public view.

A private derive is visible only in the data's module.
It is still an ordinary impl for that module's search,
and it is passable by name inside the module;
it does not enter the interface and does not affect clients.
This is the answer to "should a derived impl ever be private?":
yes, when the derived behavior is an implementation detail,
when it would expose a private representation,
or when the module wants a dictionary for its own use
without publishing a second `Ord[Person]` to its clients.

A private derive of a public data type is allowed.
A public derive of a private data type is not:
a derive cannot rise above its data.

A derived impl for a class with associated types is not in v1:
"structural" does not determine the equation (`typeclasses.md` §5.6).
A derived impl for a multi-parameter class is not in v1:
which parameter takes the data type is a decision of its own.
A data type with a higher-kinded parameter may not be derived in v1:
the generated context would need a higher-kinded class.
An empty data type does not derive in v1:
there is no constructor to generate a structural body.

### 5.4 The clause enters the table before checking

All derives of one clause enter the module's impl table before any of them is checked.
This is what lets `color-ord`'s superclass search see `color-eq`,
and it is the same rule as for hand-written impls (`typeclasses.md` §5.6).
A derive does not implicitly derive a superclass:
`deriving color-ord : Ord` needs `Eq[Color]` from the same clause or from the module.
If both a class and its superclass are derived and the superclass derive has a per-type binder,
the subclass derive writes the same binder to use the same dictionary;
otherwise the superclass search may choose another one.

The derived impl may omit a defaulted member; the class's `required` set is checked
(`typeclasses.md` §8.1).
The derived impl is checked against the data's module layers,
so a private impl of the module can take part in its field searches.

### 5.5 Examples

```mlk
pub data Color = Red | Green | Blue
    deriving color-eq : Eq,
             color-ord : Ord,
             private color-show : Show

pub data Person(name : String)
    deriving eq-person : Eq { eq-string : Eq[String] }

pub data Box[a](value : a)
    deriving show-box : Show
```

The generated impls are ordinary named impls:

```mlk
pub impl color-eq : Eq[Color] =
    fun eq(x : Color, y : Color) : Bool = ...
end

pub impl eq-person{eq-string : Eq[String]} : Eq[Person] =
    fun eq(x : Person, y : Person) : Bool =
        eq{eq-string}(x.name, y.name)
end

pub impl show-box{show-a : Show[a]} : Show[Box[a]] =
    fun show(x : Box[a]) : String = ...
end
```

The `a` of `show-box` is the data's parameter, not a parameter of the impl:
a derived impl declares no parameters of its own (`typeclasses.md` §5.6).
The first body is structural over `Color::Red`, `Color::Green`, and `Color::Blue`.
The second uses the `.name` selector of the single-constructor `Person`.
The third uses the parameter binder `show-a` for the field of type `a`.

### 5.6 Diagnostics

A deriving error is reported at the clause:

- the class is not derivable, or has the wrong arity;
- the class has an associated type, or more than one parameter;
- the data has a higher-kinded parameter;
- the data is empty;
- a per-type binder is over the data type itself;
- a per-type binder is unused (warning);
- a field type has no impl and the clause supplies no binder;
- a derived name collides with another impl of the module;
- a public derive of a private data, or a `pub` on a derive.

A field with no matching binder is not an error by itself:
the search may find an impl in the module.
The error is reported when the search fails, with the field's span and the goal.

### 5.7 Local data

A local data type derives like a module data type.
The derived impls are **local impls** in the same `local` block:
they enter the block's local table, are visible in the block's items and its `in` expression,
and do not enter any interface.
Their names are in the local impl namespace;
their visibility is local, and `private` is redundant.
The generated body sees the local data's constructors, header fields, and own fields,
and its searches use the block's layers (`typeclasses.md` §9).

The clause is written on the local data declaration exactly as on a module data:

```mlk
local
    data Color = Red | Green | Blue
        deriving color-eq : Eq
in
...
```

A local derived impl cannot escape the block, like any local impl.
A local data type with a derived impl is still sealed to the block;
the escape check of §3.8 covers the derived dictionary.

## 6. Interfaces, identity, and incrementality

### 6.1 The interface of a data type

The interface of a data type contains:

- its name and module identity;
- its parameter list: names for diagnostics, kinds, and `TypeVarId`s;
- its visibility;
- its header fields: names, types, visibility, and doc comments for the IDE;
- its public constructors: names, own fields, field labels, field types,
  and the primary-constructor flag;
- an **open** flag: whether a constructor is hidden;
- its public total labels: header fields and repeated labels whose fields are public;
- its attributes (`#[builtin]`).

It does not contain private constructors, private own fields, or their labels.
The interface is built from the data declaration's surface;
it never reads a body.
The constructor signatures are built from the full field types with the data's `TypeVarId`s;
a constructor has no type parameters of its own.

A constructor is an entity with a stable identity:
the parent data type plus the constructor's name and disambiguator.
The exact locator is an ADR-0010/ADR-0016 amendment (§6.4);
the requirement is that reordering constructors does not change identity,
renaming one does, and an import anchors the constructor entity.
A total selector is an entity in the type's namespace:
a header label is a declared data-level entity;
a repeated total label is a generated entity with a stable identity derived from the data and the label.
A constructor's own field is an entity of its constructor, for IDE go-to and find references;
a field label by itself is not a module-level entity.
A total label's selector and a constructor share the type's value namespace;
a total label may not have the same spelling as a constructor.

### 6.2 Local data identity and escape

A local data type is identified by its body and a local `LocalAdtId`,
not by a module entity.
Its constructors, header fields, and selectors are local entities in the same body.
It never enters an interface:
the escape check of §3.8 rejects a local type in any value that leaves the block.
The `Ty` representation of a local data type is an ADR-0017 amendment:
either a new `Ty::LocalAdt { owner, adt, args }` variant,
or a generalized `Ty::Adt { adt: AdtRef, args }` with a local alternative.
The rest of `Ty` — the self-contained invariant, structural equality, canonical forms —
is unchanged.
A local data type's `TypeVarId`s have a local owner;
if that is not adopted, local data has no parameters in v1.

### 6.3 What invalidates what

| change                                            | interface change           | who rechecks                        |
| ------------------------------------------------- | -------------------------- | ----------------------------------- |
| add or remove a public constructor                | yes                        | the module and its clients          |
| add the first private constructor                 | yes (the open flag)        | the module and its clients          |
| add another private constructor                   | no                         | the module only                     |
| change a public constructor's field type or label | yes                        | the module and its clients          |
| change a private constructor's fields             | no                         | the module only                     |
| add or change a header field                      | yes                        | the module and its clients          |
| add or remove a repeated public total label       | yes (the selector)         | the module and its clients          |
| rename the data type                              | yes (identity)             | the module and its clients          |
| rename a public constructor                       | yes (constructor identity) | the module and its clients          |
| rename a type parameter                           | names only                 | the module; checked bodies need not |
| change a field type's normal form through an impl | yes (canonical field type) | the module and its clients          |
| change a derived impl's generated body            | no                         | the module only                     |
| change a derived impl's head or context           | yes                        | the module and its clients          |
| change a local data type                          | no                         | the body only                       |

The "clients" column is the modules whose interfaces or bodies mention the data type.
A module that imports only a constructor and never mentions the type
still depends on the type's interface through the import;
the constructor's identity is nested in the type.

A pattern match's check reads the data type's interface,
including the open flag and the public constructor table.
A failed match still depends on that interface, as every failed check does.
Adding a constructor invalidates the body and rechecks the match;
that is how a formerly exhaustive match becomes an error.

A derived impl's generated body is a lowering/check artifact, not an interface item.
The interface of a public derived impl is its head, context, and visibility;
a constructor change that does not change those leaves the interface stable.
The data type's own interface may still change, and a client that mentions the data rechecks.

A local data type's derived impl is a local impl, so it never enters an interface;
a change to the local data rechecks the body only.

### 6.4 Passes and ADR impact

The ADT work touches these stages:

- **Lowering**: `AdtDecl` gains header fields, own fields, constructors, and a deriving clause;
  `AdtData` gains the constructor table, the header field table, and the open flag;
  `Pat` gains constructor, literal, and named patterns;
  `Expr` gains `Match`.
- **Resolution**: a type's namespace holds constructors and selectors;
  imports may name them; a pattern path anchors a constructor.
  Whether a segment such as `List` in `List::nth` denotes a type of the current module
  or a module of the project is the path rule of ADR-0004 and ADR-0032;
  this document assumes the two are told apart without a type,
  and that a path which could be both is an error.
- **Signatures/type checking**: constructor signatures, pattern typing,
  field access, selector typing, exhaustiveness, empty matches,
  and the local-data escape check.
- **MIR**: construction, tag switches, field projections, match compilation,
  and the unreachable term of an empty match.
- **Interfaces**: the header field table, the constructor table, the open flag,
  and public selectors.
- **Driver**: the data interface and the constructor table are inputs of the check;
  a failed match records them.

The ADR impact, to be named in the plan of `typeclasses.md` §11.2:

- [ADR-0002](../adr/0002-lossless-syntax-tree.md) and [ADR-0014](../adr/0014-syntactic-sugar.md):
  the CST nodes and the lowering of the short form, the header form, and the deriving clause;
- [ADR-0016](../adr/0016-inter-module-resolution.md): the data interface, constructor imports,
  header fields, and the open flag;
- [ADR-0017](../adr/0017-resolved-types.md): the local data type in `Ty`,
  and local `TypeVarId` owners;
- [ADR-0010](../adr/0010-stable-entity-identity.md): constructor and selector identity,
  and local data identity;
- [ADR-0018](../adr/0018-values-as-words.md): data representation and match compilation;
- [ADR-0011](../adr/0011-module-prelude.md): the prelude's data types and constructor re-exports;
- [ADR-0012](../adr/0012-split-the-dot-operator.md): the field-read typing rule;
- [ADR-0004](../adr/0004-module-system.md) and [ADR-0032](../adr/0032-import-trees.md):
  named imports of constructors and the no-glob rule;
- [ADR-0005](../adr/0005-compiler-pipeline.md), [ADR-0008](../adr/0008-compiler-driver.md),
  and [ADR-0009](../adr/0009-pass-contract.md): the passes and keys above.

## 7. Syntax reference

```mlk
// A short-form record: one constructor, named fields, total labels.
pub data Person(name : String, age : Int)

fun name-of(person : Person) : String = person.name

Person("Ada", 30)
Person(name = "Ada", age = 30)

// The same, written with the explicit constructor.
pub data User = User(name : String, age : Int)

// A header form: `name` is declared once and is total.
pub data Animal(name : String) =
    | Dog(age : Int)
    | Cat(lives : Int)

fun animal-name(animal : Animal) : String = animal.name
fun animal-names(animals : List[Animal]) : List[String] =
    List::map(Animal::name, animals)

Animal::Dog("Rex", 3)
Animal::Dog(name = "Rex", age = 3)

// A repeated total label, without a header.
pub data Animal2 = Dog2(name : String, age : Int) | Cat2(name : String, lives : Int)
// `Animal2::name` is total; the header form would give it one declaration.

// A sum with one positional field and named multi-field constructors.
pub data Expr =
    | Var(String)
    | Bin(lhs : Expr, op : BinOp, rhs : Expr)
    | Let(name : String, value : Expr, body : Expr)

pub data BinOp = Add | Sub | Mul | Div

// A private constructor: the type is public, the representation is not.
pub data Email = private MkEmail(String)

pub fun email(value : String) : Option[Email] =
    if valid(value) then Option::Some(Email::MkEmail(value)) else Option::None

// Inside the module that declares Email: the constructor is visible.
pub fun address-value(address : Email) : String =
    match address with
    | Email::MkEmail(value) => value
    end

// A public total label over a private constructor.
pub data Address(value : String) = private MkAddress

pub fun address-value2(address : Address) : String = address.value

// Deriving: public by default, private when it would expose the representation.
pub data Color = Red | Green | Blue
    deriving color-eq : Eq,
             color-ord : Ord,
             private color-show : Show

pub data Employee(name : String)
    deriving eq-employee : Eq { eq-string : Eq[String] }

// Pattern matching: optional first `|`, `end` to close.
fun describe(value : Expr) : String =
    match value with
    | Expr::Var(name) => name
    | Expr::Bin(lhs, op, rhs) => "bin"
    | Expr::Let(name, value, body) => name
    end

fun describe-named(value : Expr) : String =
    match value with
    | Expr::Var(_) => "var"
    | Expr::Bin(lhs = l, op = _, rhs = r) => "bin"
    | Expr::Let(name = n, value = _, body = _) => n
    end

// An empty match: the eliminator of an empty type.
pub data Void

fun absurd[a](value : Void) : a =
    match value with
    end

// Imported constructors may be written bare.
use Expr::{Bin, Var}

fun is-variable(value : Expr) : Bool =
    match value with
    | Var(_) => true
    | Bin(_, _, _) => false
    | _ => false
    end

// A local data type with a local impl and a local derive.
fun parse-and-index(input : String) : Int =
    local
        data Box = Box(String)

        data Color = Red | Green | Blue
            deriving color-eq : Eq

        impl index-box : Index[Box, Int] =
            type Output = String
            fun get(box : Box, i : Int) : String = ...
        end
    in
    ...

// In another module, the private constructor is not nameable.
// `Email` has no public constructor, so the only exhaustive match is a wildcard.
fun public-name(address : Email) : String =
    match address with
    | _ => "opaque"
    end

// A data type with parameters and kinds.
pub data Result[ok, err] = Ok(ok) | Err(err)
pub data Free[f : Type -> Type, a] = Pure(a) | Free(f[Free[f, a]])

// A zero-cost wrapper: one constructor, one field.
pub data Wrapper(Int)                    // positional field, no label
pub data Wrapper2(value : Int)           // named field, total label
pub data Wrapper3 = Wrapper3(Int)        // explicit form, positional field
pub data Wrapper4(value : Int) = Wrapper4 // header form, one field

// Builtins are opaque; their values are literals.
#[builtin]
pub data Int

#[builtin]
pub data Bool

// The prelude's ordinary data types.
pub data Option[a] = None | Some(a)
pub data List[a] = Nil | Cons(head : a, tail : List[a])
pub data Ordering = Less | Equal | Greater
```

## 8. Decisions and open questions

### 8.1 Decisions taken in this review

- **Q1/Q2. Calls and patterns are all positional or all named.**
  The constructor syntax shares the function call syntax.
  A multi-field constructor must name every field in its declaration.
  A positional call or pattern supplies the full field list in order;
  a named call or pattern supplies every full field by label, in any order.
  Mixing is an error.
  A named pattern writes `_` for a field it does not bind; omitted fields are not a v1 feature.
  A constructor with a single positional field has no label and only a positional form.
  The function side of named arguments is a separate planned feature;
  the constructor side is fixed here.

- **Q3. Case convention.**
  Constructor names begin with an uppercase letter; value binding names begin
  with a lowercase letter or a caseless letter.
  Pattern disambiguation is lexical.
  A caseless name cannot be a constructor; a type with a caseless name uses an explicit
  cased constructor.
  A constructor alias in a `use` must be uppercase.
  This is a documented Unicode limitation.

- **Q5. A non-exhaustive match is an error.**
  A redundant arm is a warning.
  The diagnostic carries a witness.

- **Q6. `let` and parameters take only irrefutable patterns.**
  A refutable pattern is an error with a suggestion to use `match`.

- **Q7. The primary constructor is available bare.**
  `Person("Ada", 30)` is the ordinary spelling; `Person::Person` is legal but redundant.

- **Q9. Local data is a module data type except that it cannot escape.**
  It supports parameters, kinds, recursion, the short/explicit/header forms,
  header fields, private constructors, empty data, and deriving.
  Its derived impls are local impls in the same block.
  It has no `pub` and no interface; `private` on its constructors is redundant.
  The one scoping restriction is that its field types may not capture
  a type parameter of the enclosing function, because the sealed-head rule
  of `typeclasses.md` §9 forbids the resulting local impl capture.
  Whether that capture should be allowed is Q9a in §8.2.

- **Q10. Both an empty data type and an empty match are in v1.**
  `data Void` has no values; `match value with end` is exhaustive when the scrutinee's
  type is empty, and it has the expected type (or a fresh type variable).
  It lowers to an unreachable term.
  A wildcard on an empty type is redundant; the empty match is the canonical eliminator.
  A match with no arms on a non-empty or open type is a non-exhaustive error.
  The first draft deferred the empty match to keep the checker's matrix non-empty;
  there is no fundamental difficulty: it needs a bottom-like result type (a fresh variable
  or the expected type) and an unreachable MIR term, both local additions.

- **Q11. `String` everywhere.**
  The builtin string type is `String`.
  The earlier `Str` spelling is retired and has been replaced in `typeclasses.md`.

- **Q12. The leading `|` in a match is optional.**
  The first arm may be written with or without `|`; every later arm starts with `|`.
  A data declaration's leading `|` after `=` is optional as before.
  The draft required the match `|` only for uniformity; no parsing or semantic
  reason requires it, so the friendlier optional form wins.

### 8.2 Open questions

#### Q4. Are total labels header fields, repeated constructor fields, or both?

The proposal in this document is **both**:

- a header field is a single, data-level total label with a doc comment, go-to,
  find references, and a stable position: `data Animal(name : String) = Dog(age : Int) | Cat(lives : Int)`;
- a label declared in every constructor with the same type is also total:
  `data Animal = Dog(name : String, age : Int) | Cat(name : String, lives : Int)`;
- the header is the single-entity form; the repeated form is the explicit form
  and has no single declaration for IDE doc comments;
- a constructor-specific label (not in every constructor) is not total.

The alternatives:

- **Header only.**
  A total label must be declared in the header; a repeated constructor field is not total.
  This is the simplest entity model: every total label has one declaration.
  It makes `data Person = Person(name : String)` lose `.name`, because the field is
  constructor-specific; the short form `data Person(name : String)` has the header.
- **Repeated only.**
  A total label is a label in every constructor; no header syntax.
  This is the most explicit and has no extra declaration, but a multi-constructor common
  field is repeated, and the IDE has several declarations for one label.
- **Both (proposal).**
  The most ergonomic and the most rules; the header is the recommended form when a
  single doc comment and a stable entity matter.

The document currently assumes both. The question is whether the extra rule is worth it,
or whether the language should have only the header form.

#### Q8. Is a total selector a first-class value?

The draft says yes: `T::label` is a value, usable with `map`, `fold`, and `->`.
A header label is a declared entity, so this is natural.
A generated selector for a repeated total label would be a synthetic entity;
its identity and IDE behavior need a decision.
Holding Q8 until Q4 is settled.

#### Q9a. May a local data capture the enclosing function's type parameter?

The draft forbids it, following the sealed-head rule of `typeclasses.md` §9.
Allowing it would make a local data's field type depend on the function's instantiation,
and a local impl over that data would capture the type parameter;
the local impl would need to be parameterized by it, and the sealed-head rule would change.
The alternative is to allow the capture, with the local data and its local impls
treated as parameterized by the enclosing function's type variables.
This is a separate decision about local impls, not about data syntax.

#### Q13. Is representation erasure a guarantee, and is there a `newtype` keyword?

The draft proposes:

- **type identity is never erased**: `Wrapper` and `Int` are distinct,
  and there is no implicit coercion;
- **representation is erased for exactly one constructor and exactly one field**:
  the value is the field's word, construction/destruction is identity,
  and there is no tag or allocation;
- the guarantee is attached to the shape, not to a keyword;
- a `newtype` keyword is deferred; it could enforce the shape and document intent,
  but it would not change the representation; it might later enable deriving by delegation.

The open choices:

- **Guarantee or optimization.**
  Is the one-field representation a language guarantee, or may a back end box it?
  The draft makes it a guarantee; a language guarantee is testable and keeps
  the abstraction tools zero-cost, while an optimizer choice is less binding.
- **Keyword or no keyword.**
  Without a keyword, any one-field data is a newtype; the shape is the contract.
  With a keyword, `newtype Wrapper = Wrapper(Int)` states the intent and can enforce
  one field/one constructor, while `data` may have a tag; deriving delegation can be
  attached to the keyword.
  The draft has no keyword in v1.

## 9. Deferred features

- **GADTs and existential fields.**
  Constructors with a return type, `forall` fields, and type equalities introduced by matching.
  They change pattern typing from unification to refinement and are a separate feature.
- **Strictness annotations, unboxed fields, and a distinct `newtype` declaration.**
  Every field is strict and represented as a word;
  a one-field data type is representation-erased (§3.9);
  a `newtype` keyword and deriving by delegation are deferred.
- **Row polymorphism, extensible variants, and polymorphic variants.**
  A data type is closed; the only openness is the private-constructor flag.
- **Or-patterns, guards, `as`-patterns, range patterns, record-rest patterns,
  omitted fields in named patterns, view patterns, active patterns, and pattern synonyms.**
  The v1 pattern language is the smallest one that makes sums and products usable.
- **Private fields.**
  A field is as visible as its constructor, or as visible as the data for a header field.
- **User-defined deriving, per-field deriving, and deriving for higher-kinded parameters.**
  The compiler's derivable set is closed and the v1 context is per-type.
- **Deriving for empty data.**
  An empty data type has no constructor to derive over.
- **Named parameters of functions.**
  Planned as a separate feature; the constructor side of the call syntax is fixed here.
- **Anonymous records and record literals.**
  A data type with one constructor and named fields is the record;
  there is no structural record type and no `{ field = value }` literal.
- **Record update syntax.**
  No `value with { field = … }`; write a constructor call or a function.
- **Type families and associated-type equations beyond `typeclasses.md` §4.**
  Data declarations may mention canonical projections;
  the equation system is the typeclasses document's.
- **Effect handlers and row-based effects in field types.**
  The `{}` braces are taken by dictionaries and effects are a separate design.
- **Dynamic dispatch.**
  No runtime class dictionaries beyond the static ones of `typeclasses.md` §10.
- **A separate `opaque` declaration.**
  A public data type with a private constructor is the abstraction tool.
- **Capturing a function type parameter in local data.**
  The draft forbids it; Q9a in §8.2.

## 10. Related designs and references

- **Haskell** is the source of the ergonomics:
  sums with named fields, pattern matching, deriving, and record selectors.
  It is also the source of the lessons not to repeat:
  partial record selectors, record-field name clashes, lazy fields
  ,
  and deriving that silently exposes a representation.
  This design takes the data declarations and the deriving,
  makes field access total, and makes constructor visibility explicit.
- **OCaml** is the closest relative of the surface:
  variants, records, `match … with`, and exhaustive pattern warnings.
  Private types in OCaml motivate the private constructor;
  the difference here is that privacy is per constructor, not per type,
  and the open flag is in the interface.
- **Rust** is the source of the exhaustiveness error, the private field idea,
  and `#[derive]`.
  The differences are:
  a data type is not a struct or an enum with two field shapes;
  a multi-field constructor names its fields;
  a sum has no field access in Rust, while this design allows it when the label is total.
- **ML** is the source of the `data … = … | …` shape and `match … end`.
  The constructor capitalization convention is Haskell/OCaml's;
  this design makes it lexical and enforced.
- **Newtype and representation erasure**:
  Haskell's `newtype` is the closest precedent for a nominal one-field type with no
  runtime tag; this design generalizes it to every one-constructor/one-field data
  and defers the keyword.
- **Pattern-matching compilation and coverage**:
  Philip Wadler, _Efficient compilation of pattern matching_, 1987;
  Luc Maranget, _Warnings for pattern matching_, 2007;
  Lennart Augustsson, _Compiling pattern matching_, 1985.
- **Type classes and HKT**: [`typeclasses.md`](typeclasses.md);
  its §3 fixes the type language this document's field types use,
  its §5.6 fixes deriving, and its §9 fixes local impls and local data.
- **Pipeline and stages**: [ADR-0005](../adr/0005-compiler-pipeline.md).
- **Modules and imports**: [ADR-0004](../adr/0004-module-system.md),
  [ADR-0032](../adr/0032-import-trees.md).
- **Interfaces**: [ADR-0016](../adr/0016-inter-module-resolution.md).
- **Resolved types**: [ADR-0017](../adr/0017-resolved-types.md).
- **Values as words**: [ADR-0018](../adr/0018-values-as-words.md).
- **Field access and calls**: [ADR-0012](../adr/0012-split-the-dot-operator.md).
- **Prelude**: [ADR-0011](../adr/0011-module-prelude.md).
