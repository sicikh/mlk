# Keep only the builtins the library cannot express

- Status: proposed
- Date: 2026-12-03

## Context and Problem Statement

A builtin is a declaration the compiler implements.
The standard library is written in MLK, and every name the compiler implements itself is a part
of the language that the library cannot replace, test, or change without a compiler release.
The string functions of the library grew one useful operation at a time:
equality, concatenation, the decimal text of an integer, and the quoted spelling of a text.
Only some of them are operations the language cannot express, and the rest are library code
that happened to be written in the compiler.

The question: which operations over a builtin type must the compiler provide, and which belong
to the library?

## Decision Drivers

- A builtin is a commitment of the language, not a convenience of one library version.
- The library is where a behavior a person can read and test belongs ([ADR-0015](0015-standard-library.md)).
- A builtin is implemented twice — by the interpreter and by the back end — and the two have
  to agree; every builtin is a differential test the compiler pays for.
- The compiler's string operations are written in the target's instructions and cannot be
  inlined, optimized, or specialized by the library author.
- A primitive that a library operation genuinely needs stays, even when its name is not the
  name a person would choose.

## Considered Options

- **Keep the four string operations** — equality, concatenation, decimal text, quoted spelling.
- **Keep concatenation and quoted spelling** — the two the language cannot write over a string
  without a byte.
- **Keep only concatenation** — the smallest set, at the price of a quoted spelling written in
  the library with a new byte primitive.
- **No builtin functions at all** — every operation is a library function over new primitives
  of the data type.

## Decision Outcome

Chosen option: "Keep concatenation and quoted spelling".

### The library's builtins

The standard library declares these builtins, and no others:

```mlk
#[builtin] pub data Int
#[builtin] pub data Unit
#[builtin] pub data String
#[builtin] pub data Bool

#[builtin] pub fun string-append(left: String, right: String): String
#[builtin] pub fun string-quoted(value: String): String
```

The four data types are the values a literal writes and the values the representation of a word
is defined for ([ADR-0018](0018-values-as-words.md)).
They cannot be ordinary data types:
the compiler decides their representation, and a value of one is not a constructor application.

`string-append` is the only way the language allocates a string of its own: a string is a GC
array of bytes, and a program that builds one has to concatenate the pieces it has.
`string-quoted` is the canonical spelling of a string, and the escapes are a rule of the
language's literals; the implementation reads the bytes of the UTF-8 array, which the language
cannot do.

### Equality is an operator, not a declaration

`==` and `!=` over two strings are primitives of MIR and of the back end.
A string literal pattern uses the equality as well.
No module declares the operation: the standard library's `Eq[String]` impl writes `x == y`,
and the operator is what the language has.

The declaration `string-eq` is removed.
A program that wants a name for it writes a library function,
and the standard library's `Eq` is that function's only common shape.

### The decimal text is a library function

`int-to-string` is written in `std::string` with division, multiplication, and
`string-append`:

- the digits of a number are the remainders of division by ten;
- the recursion builds the more significant digits first;
- a negative number is handled without negating it, because the smallest `Int` is its own
  magnitude in 31 bits.

The function is checked, compiled, and optimized like any other library function, and a future
specialization of `Show[Int]` can replace it without a language change.

### The quoted spelling stays a builtin

A quoted spelling written in the library would need a primitive that reads a byte and a
primitive that makes a string of one byte.
Both are string operations the language does not otherwise have,
and the first would also make the interpreter's string representation observable in a way the
language has not decided.
The spelling is a rule of the literals; it stays where the literals are.

### Positive Consequences

- The compiler implements two string operations instead of four, and the differential surface
  of the interpreter and the back end shrinks with them.
- `int-to-string` is library code: its tests are ordinary tests, and a better algorithm is a
  change to one module.
- `Eq[String]` uses the operator a person already knows, and the language has one spelling of
  string equality.
- A builtin is now a thing the language cannot express; a library convenience is not.

### Negative Consequences

- The converter is slower than the former target-instruction helper; it allocates one string
  per digit.
- The quoted spelling remains a compiler operation, and a library that wants another spelling
  needs its own implementation and a byte primitive that does not exist yet.
- The operator `==` is over `Int`, `Bool`, and `String` for now; the type-class `Eq` is still
  what a generic program uses.

## Links

- Values as words, and the string representation: [0018](0018-values-as-words.md)
- The standard library: [0015](0015-standard-library.md)
- Derived `Show`, whose bodies use `string-append`: [0039](0039-deriving-equality-ordering-and-show.md)
- MIR primitives: [0019](0019-mir.md)
- Implementation: `library/std/core.mlk`, `library/std/string.mlk`, `mlkc-hir-ty`,
  `mlkc-mir-build`, `mlkc-interp`, `mlkc-codegen-wasm`
