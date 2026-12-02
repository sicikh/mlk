//! What lowering reports: the errors of a module, and where they are.
//!
//! An error is a value, not a sentence. What lowering found is a kind --- the module declares a
//! name twice, an attribute means nothing, an external function has a body --- and the facts it
//! is about, in the terms of the HIR: a name, a path, the declaration that lost. A caller
//! matches on it, counts it, and gives it a code ([`DiagKind`]); a reader reads its
//! [message](LoweringError::message), which is a rendering of the facts and a step of its own.

use std::fmt;

use mlkc_diagnostics::{Category, DiagKind, Diagnostic, Level};
use mlkc_hir_def::{
    AdtLoc, EntityLoc, FunctionLoc, ItemKind, ItemLoc, ItemLocLike, Name, PlainPath,
};
use mlkc_span::Span;

/// What a module says that the HIR cannot hold, and what the language does not allow.
///
/// The facts of an error are the ones the HIR knows: a name, a path of names, the declaration
/// that is out of place. Nothing here is a position or a text range: where the error is, is
/// [`LoweringDiag::span`], and the rest of the HIR is what a rendering is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoweringError {
    /// The module declares one name twice where the name means one thing.
    DuplicateName {
        /// The declaration that lost: the first declaration is what the name denotes.
        item: ItemLoc,
    },
    /// A declaration carries an attribute the language has no meaning for.
    UnknownAttribute {
        /// The name written between the `#[` and the `]`.
        name: Name,
    },
    /// A declaration writes the same attribute twice.
    ///
    /// An attribute is a thing the declaration says about itself, and a declaration that
    /// says it twice says no more than one that says it once: the second writing is what a
    /// reader is told about.
    RepeatedAttribute {
        /// The name written between the `#[` and the `]`.
        name: Name,
    },
    /// A function declares one parameter name twice.
    ///
    /// The parameters of a function are what its body binds, and a name a body reads is one
    /// name: two parameters written under one name are two arguments a reader cannot tell
    /// apart, and which of the two a use of the name means is not something the module says.
    DuplicateParameterName {
        /// The function.
        function: FunctionLoc,
        /// The name the parameters share.
        name: Name,
    },
    /// A data type declares one constructor name twice.
    DuplicateConstructorName {
        /// The data type.
        data: Name,
        /// The name the second constructor is written with.
        name: Name,
    },
    /// A constructor or a data type declares one field label twice.
    DuplicateFieldLabel {
        /// The data type.
        data: Name,
        /// The constructor that declares the second field, or `None` for a header field.
        constructor: Option<Name>,
        /// The label the second field is declared under.
        name: Name,
    },
    /// A constructor's own field repeats a label the header of the data type declares.
    ConstructorFieldRepeatsHeader {
        /// The data type whose header declares the label.
        data: Name,
        /// The constructor whose field repeats it.
        constructor: Name,
        /// The label the constructor repeats.
        name: Name,
    },
    /// A field is positional where the language requires a name.
    ///
    /// Only a constructor with no header and exactly one own field may write it positionally;
    /// a header field, and every field of a constructor with two or more full fields, names
    /// itself.
    PositionalFieldWithoutAName {
        /// The data type.
        data: Name,
        /// The constructor that declares the field, or `None` for a header field.
        constructor: Option<Name>,
    },
    /// A constructor begins with a letter that is not uppercase.
    ///
    /// A constructor begins with an uppercase letter and a binding does not, which is what
    /// tells the two apart where both are written as a name ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    ConstructorNotCased {
        /// The data type the constructor belongs to.
        data: Name,
        /// The name the constructor is written with.
        name: Name,
    },
    /// A data type declares one parameter name twice.
    DuplicateDataParameter {
        /// The data type.
        data: Name,
        /// The name the second parameter is written with.
        name: Name,
    },
    /// A type alias declares one parameter name twice.
    DuplicateAliasParameter {
        /// The alias.
        alias: Name,
        /// The name the second parameter is written with.
        name: Name,
    },
    /// A type is written where the kind of a parameter belongs.
    ///
    /// A kind is `Type` or an arrow between kinds, and it is lexical: a name of a type is not
    /// a kind, and nothing infers one.
    NotAKind {
        /// The parameter whose kind is written.
        parameter: Name,
    },
    /// A string literal holds an escape the language has no meaning for.
    ///
    /// What an escape the language does know is a character it stands for, and one it does
    /// not know is the two characters it is written with: a literal that holds one is read as
    /// far as it can be read, and what a reader is told about is the sequence.
    UnknownEscape {
        /// The escape as it is written: the backslash, and the character it escapes.
        escape: String,
    },
    /// A `deriving` clause names a class the first version does not derive.
    ///
    /// The derivable set is closed: the compiler knows how to generate `Eq` and nothing else
    /// yet ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    UnsupportedDerive {
        /// The class the clause names.
        class: Name,
    },
    /// An `impl` argument names no class application: what follows `impl` is not a path.
    ImplArgumentNotAClass {
        /// The function whose parameter hides its type.
        function: Name,
    },
    /// An `impl` argument binds no name, and its bound is the binder's name.
    ImplArgumentWithoutAName {
        /// The function whose parameter hides its type.
        function: Name,
        /// Which parameter hides it, counted from the start of the declaration.
        parameter: usize,
    },
    /// An `impl` stands somewhere other than the top of a function parameter.
    ///
    /// A local function binds no type parameter and no constraint yet, and an opaque result
    /// type is deferred ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    ImplTypeHere {
        /// The function the type is written in.
        function: Name,
    },
    /// A derived impl is written `pub`, and the data it derives for is not public
    /// ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    DeriveRaisesVisibility {
        /// The name the derived impl is written under.
        implementation: Name,
    },
    /// An impl declared inside a body writes an attribute.
    ///
    /// What an attribute of the language says is about an item of a module, and a local impl
    /// is not one ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplAttribute {
        /// The impl.
        implementation: Name,
        /// The attribute as it is written.
        attribute: Name,
    },
    /// An impl declared inside a body is declared public.
    ///
    /// What `pub` reaches is a module, and a local impl is visible in its `local` block alone
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplVisibility {
        /// The impl.
        implementation: Name,
    },
    /// An impl declared inside a body is declared `explicit`.
    ///
    /// A local impl is already reachable by its name alone, and an explicit impl is named by
    /// the modules its table serves ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplExplicit {
        /// The impl.
        implementation: Name,
    },
    /// An impl declared inside a body is an alias of an entry.
    ///
    /// A local alias is a dictionary of the block, and resolving its entry where the alias is
    /// declared is not read yet ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplAlias {
        /// The impl.
        implementation: Name,
    },

    /// A data type declared inside a body writes an attribute.
    ///
    /// What an attribute of the language says is about an item of a module, and a local data
    /// type is not one ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    LocalDataAttribute {
        /// The data type.
        data: Name,
        /// The attribute as it is written.
        attribute: Name,
    },
    /// A data type declared inside a body is declared `pub`.
    ///
    /// What `pub` reaches is a module, and a local data type is visible in its `local` block
    /// alone ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    LocalDataVisibility {
        /// The data type.
        data: Name,
    },
    /// A constructor declared inside a body is declared `private`.
    ///
    /// The block is the whole visibility of the type, so the modifier says nothing; the
    /// constructor is visible in the block either way ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    LocalPrivateConstructor {
        /// The data type.
        data: Name,
        /// The constructor.
        constructor: Name,
    },
    /// A `deriving` entry of a data type declared inside a body is written with a visibility.
    ///
    /// A derived impl of a local data type is a local impl of the same block, which has no
    /// interface: the modifier says nothing ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    LocalDeriveVisibility {
        /// The data type.
        data: Name,
        /// The impl the entry writes.
        implementation: Name,
    },
    /// An integer literal does not fit the value the HIR holds it in.
    IntegerLiteralTooLarge {
        /// The literal as the module wrote it.
        literal: String,
    },
    /// A path that names something of the project carries type arguments.
    ///
    /// A path of the project is a path of names: what a segment could be applied to is a type
    /// of the language, and the stage that resolves a path is what reads the names after it.
    PathIsNotPlain {
        /// The path as far as it is a path of names.
        path: PlainPath,
    },
    /// A path rooted at the project is applied to type arguments.
    ///
    /// The keyword names the project the module is written in, and a project is not a type:
    /// there is nothing for an argument written at it to be applied to. What a root written as
    /// a name denotes is not a module's to decide, and whether an argument belongs to it is
    /// what the stage that holds the scopes reads.
    ProjectWithTypeArguments {
        /// The path as far as it is a path of the project.
        path: PlainPath,
    },
    /// `#[extern]` is on a function that declares a body.
    ExternFunctionHasBody {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[builtin]` is on a function that declares a body.
    ///
    /// What a builtin does is the compiler's, and the declaration is what puts its name in the
    /// scope of the module: a body here is a body nothing calls.
    BuiltinFunctionHasBody {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[expect]` is on a function that declares a body.
    ///
    /// An expected function is the declaration of a name an actual function implements: the
    /// body of one would be a second implementation, and the language has one.
    ExpectFunctionHasBody {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[actual]` is on a function that declares no body.
    ///
    /// An actual function is the implementation of an expected declaration, and a declaration
    /// without a body implements nothing.
    ActualFunctionWithoutBody {
        /// The function.
        function: FunctionLoc,
    },
    /// A function carries both `#[expect]` and `#[actual]`.
    ///
    /// An expected declaration says what a platform provides, and an actual function says what
    /// this platform provides: one declaration cannot be both.
    ExpectActualConflict {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[expect]` is on a function that is not public.
    ///
    /// An expected declaration is a name of the interface of its module: a caller that reads it
    /// is another module, and a function the module keeps to itself is not one.
    ExpectFunctionNotPublic {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[actual]` is on a function that is not public.
    ///
    /// The implementation stands in for a name of another module, so a module that calls the
    /// expected function has to reach it: an actual function is public.
    ActualFunctionNotPublic {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[extern]` is on a data type, and the language has no external data types yet.
    ExternAdt {
        /// The data type.
        adt: AdtLoc,
    },
    /// `#[entry]` is on a data type, and an entry point is a function.
    EntryAdt {
        /// The data type.
        adt: AdtLoc,
    },
    /// `#[entry]` is on a function that is not public.
    ///
    /// An entry point is where a program begins: the host calls it from outside the module, and
    /// a function the module keeps to itself is one nothing outside it can call.
    EntryFunctionNotPublic {
        /// The function.
        function: FunctionLoc,
    },
    /// `#[entry]` is on a function the program does not write.
    ///
    /// An entry point is where the program begins, and a program begins in a body of its own:
    /// a function declared `#[extern]` is implemented by the host, and one declared
    /// `#[builtin]` by the compiler, so neither is where a person's program begins.
    EntryFunctionNotWritten {
        /// The function.
        function: FunctionLoc,
    },
    /// A public function does not declare the type of its result.
    ///
    /// A caller of a public function depends on it, and the surface of the module it is in has
    /// to say what a call of it gives back ([ADR-0004][adr-0004]).
    ///
    /// [adr-0004]: ../../docs/adr/0004-module-system.md
    PublicFunctionWithoutResult {
        /// The function.
        function: FunctionLoc,
    },
    /// A public function has a parameter whose type is not declared.
    PublicParameterWithoutType {
        /// The function.
        function: FunctionLoc,
        /// The name the parameter binds, if it binds one: a parameter that binds none is one
        /// a reader is told about by where it stands, which is the span of the error.
        parameter: Option<Name>,
    },
    /// A name an import brings in is also a name the module declares.
    ///
    /// A name means one thing in a module, and the two say two: what a use of the name means
    /// is the declaration, which the module wrote itself, and the import of it is what a
    /// reader is told about.
    ImportOfDeclaredName {
        /// The name, which is what both of them are about.
        name: Name,
        /// The declaration the name denotes.
        declaration: EntityLoc,
    },
    /// A name the module is written with is not a name the module may write.
    ///
    /// A name written where a type belongs is a name of the module --- an entity of it, or an
    /// import of it --- or the name of a project the module may name; a name written where
    /// a value belongs is one of those, or a binding of the body it is written in. A name that
    /// is none of them is a name nothing resolves, and that the module alone decides: the
    /// module is where a reader is told about it ([ADR-0004][adr-0004]).
    ///
    /// [adr-0004]: ../../docs/adr/0004-module-system.md
    UnresolvedName {
        /// The name the path is rooted at.
        name: Name,
    },
    /// A function declared inside a body declares no body of its own.
    ///
    /// A function of a module may be implemented elsewhere --- an external function, a builtin
    /// --- and a `local` declares a function where the body of it is: there is nothing else it
    /// could be, and a declaration without a body is a declaration nothing implements.
    LocalFunctionWithoutBody {
        /// The name the function is declared under.
        name: Name,
    },
    /// A function declared inside a body carries an attribute.
    ///
    /// The attributes of the language --- `extern`, `builtin`, `entry` --- are read on the items
    /// of a module: what one says about a declaration is how an item of a module is implemented
    /// or reached, and a function declared inside a body is implemented by its own body and
    /// reached by its own name. No attribute means anything on one of those yet.
    LocalFunctionAttribute {
        /// The function.
        function: Name,
        /// The attribute as it is written.
        attribute: Name,
    },
    /// A function declared inside a body is declared public.
    ///
    /// What `pub` reaches is a module, and a function declared inside a body is not an item of
    /// one: nothing outside the body sees it.
    LocalFunctionVisibility {
        /// The function.
        function: Name,
    },
    /// A function declared inside a body reads a binding of the body that declares it.
    ///
    /// A function declared inside a body is given its own parameters only: without an
    /// environment of its own, a name the body that declares it binds is out of its reach.
    LocalFunctionReadsOuterBinding {
        /// The function.
        function: Name,
        /// The name the function reads, or `None` when it reads the value a pipeline of the body
        /// that declares it passes, which is bound under a name no module can write.
        name: Option<Name>,
    },
    /// A `local` declares an item the language does not hold inside a body yet.
    ///
    /// The items of a `local` are the items of a module, and the language has to work out what
    /// each of them is inside a body: a function is read today, and the rest of them is not.
    LocalItemNotRead {
        /// The kind of the item.
        kind: ItemKind,
    },
    /// A class declares the same member name twice.
    ///
    /// The members of a class are its namespace, and a name of it is one name: the same rule
    /// the module's own names follow ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    DuplicateClassMember {
        /// The class.
        class: Name,
        /// The name the members share.
        name: Name,
    },
    /// An impl declares the same member name twice.
    DuplicateImplMember {
        /// The impl, as it is written.
        implementation: Name,
        /// The name the members share.
        name: Name,
    },
    /// A declaration writes the same type parameter twice.
    ///
    /// A type parameter names one type variable, and two parameters written under one name
    /// are two variables a reader cannot tell apart ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    DuplicateTypeParameter {
        /// The declaration, as it is written.
        declaration: Name,
        /// The name the parameters share.
        name: Name,
    },
    /// A member of a class or of an impl carries a visibility of its own.
    ///
    /// A member is as visible as its owner: what a module shows of a class or an impl is the
    /// class or the impl, and the names inside it are the names of that one thing
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    MemberVisibility {
        /// The class or the impl.
        owner: Name,
        /// The member.
        member: Name,
    },
    /// The body of a member of a class or of an impl is not read yet.
    ///
    /// A body of a member is a body of its own, and the identity it is checked under is not
    /// part of the HIR yet. What the declaration says of the member --- its signature --- is
    /// read all the same.
    MemberBodyNotRead {
        /// The class or the impl.
        owner: Name,
        /// The member.
        member: Name,
    },
    /// A method of an impl declares no body.
    ///
    /// A member of a class may be a declaration; a member of an impl is the implementation of
    /// one, and an impl that writes none implements nothing ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    ImplMemberWithoutBody {
        /// The impl, as it is written.
        implementation: Name,
        /// The method.
        member: Name,
    },
    /// An associated type of an impl declares no equation.
    ///
    /// The class declares an associated type and the impl provides what it stands for; an
    /// equation without a right side is a declaration of nothing ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    ImplAssocWithoutEquation {
        /// The impl, as it is written.
        implementation: Name,
        /// The associated type.
        member: Name,
    },
    /// A class declares the formula of its required members twice.
    DuplicateRequired {
        /// The class.
        class: Name,
    },
}

impl LoweringError {
    /// The message of the error, in one line.
    ///
    /// Rendering is apart from the value because an error is a fact and a message is what a
    /// caller makes of it: it keeps the fact for as long as it wants and renders it where a
    /// reader reads it. Everything a message is made of is what the error holds; a caller that
    /// knows more than the HIR does --- what the file of a module is called, which language the
    /// reader reads --- renders the [`Diagnostic`] the error becomes, not the error.
    pub fn message(&self) -> String {
        match self {
            Self::DuplicateName { item } => {
                match item.name() {
                    // What the message is about is the name the module wrote, which both of the
                    // declarations wrote: which of the two lost is what the span says.
                    Some(name) => {
                        format!(
                            "`{} {name:?}` is declared more than once in this module",
                            item.kind().keyword(),
                        )
                    },
                    None => format!("`{item:?}` is declared more than once in this module"),
                }
            },
            Self::UnknownAttribute { name } => {
                format!("the language has no attribute `{name:?}`")
            },
            Self::UnsupportedDerive { class } => {
                format!("the compiler does not derive `{class:?}`")
            },
            Self::ImplArgumentNotAClass { function } => {
                format!(
                    "a parameter of `{function:?}` hides its type behind `impl`, and what follows \
                     it is not a class application"
                )
            },
            Self::ImplArgumentWithoutAName {
                function,
                parameter,
            } => {
                format!(
                    "parameter #{parameter} of `{function:?}` hides its type behind `impl`, and \
                     binds no name for the dictionary"
                )
            },
            Self::ImplTypeHere { function } => {
                format!(
                    "`{function:?}` writes `impl` where a parameter's implementing type belongs, \
                     and that is the only place it stands for now"
                )
            },
            Self::DeriveRaisesVisibility { implementation } => {
                format!(
                    "`{implementation:?}` is a public derived impl, and the data type it derives \
                     for is not public"
                )
            },
            Self::LocalImplAttribute {
                implementation,
                attribute,
            } => {
                format!(
                    "`{implementation:?}` is an impl declared in a `local`, and it carries \
                     `{attribute:?}`"
                )
            },
            Self::LocalImplVisibility { implementation } => {
                format!("`{implementation:?}` is an impl declared in a `local`, and it is `pub`")
            },
            Self::LocalImplExplicit { implementation } => {
                format!(
                    "`{implementation:?}` is an impl declared in a `local`, and it is `explicit`"
                )
            },
            Self::LocalImplAlias { implementation } => {
                format!(
                    "`{implementation:?}` is an impl declared in a `local`, and it names an entry \
                     rather than writing its members"
                )
            },

            Self::LocalDataAttribute { data, attribute } => {
                format!(
                    "`{data:?}` is a data type declared in a `local`, and it carries \
                     `{attribute:?}`"
                )
            },
            Self::LocalDataVisibility { data } => {
                format!("`{data:?}` is a data type declared in a `local`, and it is `pub`")
            },
            Self::LocalPrivateConstructor { data, constructor } => {
                format!(
                    "`{constructor:?}` is a constructor of the data type `{data:?}` declared in a \
                     `local`, and every constructor of the block is visible"
                )
            },
            Self::LocalDeriveVisibility {
                data,
                implementation,
            } => {
                format!(
                    "`{implementation:?}` is a derived impl of the data type `{data:?}` declared \
                     in a `local`, and every impl of the block is visible there"
                )
            },
            Self::UnresolvedName { name } => {
                format!("the name `{name:?}` is not a name of this module, and names no project")
            },
            Self::RepeatedAttribute { name } => {
                format!("the attribute `#[{name:?}]` is written more than once on one declaration")
            },
            Self::DuplicateParameterName { function, name } => {
                format!(
                    "`{function:?}` declares the parameter `{name:?}` more than once, and a \
                 body cannot tell the two apart",
                )
            },
            Self::DuplicateConstructorName { data, name } => {
                format!(
                    "`{data:?}` declares the constructor `{name:?}` more than once, and a \
                 value cannot tell the two apart",
                )
            },
            Self::DuplicateFieldLabel {
                data,
                constructor,
                name,
            } => {
                match constructor {
                    Some(constructor) => {
                        format!(
                            "`{constructor:?}` declares the field `{name:?}` of `{data:?}` more than \
                     once, and a named pattern cannot tell the two apart",
                        )
                    },
                    None => {
                        format!(
                            "the header of `{data:?}` declares the field `{name:?}` more than once, \
                     and a field read cannot tell the two apart",
                        )
                    },
                }
            },
            Self::ConstructorFieldRepeatsHeader {
                data,
                constructor,
                name,
            } => {
                format!(
                    "`{constructor:?}` declares the field `{name:?}`, which the header of \
                 `{data:?}` declares already: a constructor's own field may not repeat a \
                 header label",
                )
            },
            Self::PositionalFieldWithoutAName { data, constructor } => {
                match constructor {
                    Some(constructor) => {
                        format!(
                            "`{constructor:?}` of `{data:?}` writes a field positionally, and only a \
                     constructor with no header and exactly one own field may do so",
                        )
                    },
                    None => {
                        format!(
                            "the header of `{data:?}` writes a field positionally, and a header field \
                     names itself",
                        )
                    },
                }
            },
            Self::ConstructorNotCased { data, name } => {
                format!(
                    "the constructor `{name:?}` of `{data:?}` begins with a letter that is not \
                     uppercase, and a constructor begins with an uppercase letter while a \
                     binding does not",
                )
            },
            Self::DuplicateDataParameter { data, name } => {
                format!(
                    "`{data:?}` declares the parameter `{name:?}` more than once, and a field \
                     type cannot tell the two apart",
                )
            },
            Self::DuplicateAliasParameter { alias, name } => {
                format!(
                    "`{alias:?}` declares the parameter `{name:?}` more than once, and the right \
                     side of the alias cannot tell the two apart",
                )
            },
            Self::NotAKind { parameter } => {
                format!(
                    "the kind written for `{parameter:?}` is not a kind: a kind is `Type` or an \
                     arrow between kinds, as in `Type -> Type`",
                )
            },
            Self::UnknownEscape { escape } => {
                format!("the language has no escape `{escape}`")
            },
            Self::IntegerLiteralTooLarge { literal } => {
                format!(
                    "the integer literal `{literal}` does not fit the value the HIR holds it in"
                )
            },
            Self::PathIsNotPlain { path } => {
                format!(
                    "`{path}` is not a path of names: the type argument at one of its segments \
                 belongs to a type, and not to a path of the project",
                )
            },
            Self::ProjectWithTypeArguments { path } => {
                format!(
                    "`{path}` is rooted at the project, which is not a type: the type arguments \
                 written at it are applied to nothing",
                )
            },
            Self::ExternFunctionHasBody { function } => {
                format!(
                    "`{function:?}` is declared `#[extern]`, and an external function is implemented \
                 outside the project: it has no body here",
                )
            },
            Self::ExpectFunctionHasBody { function } => {
                format!(
                    "`{function:?}` is declared `#[expect]`, and an expected function is the \
                 declaration of a name an actual function implements: it has no body here",
                )
            },
            Self::ActualFunctionWithoutBody { function } => {
                format!(
                    "`{function:?}` is declared `#[actual]` and declares no body, and the \
                 implementation of an expected function is what it is",
                )
            },
            Self::ExpectActualConflict { function } => {
                format!(
                    "`{function:?}` is declared both `#[expect]` and `#[actual]`: a declaration \
                 is either the name a platform provides or the implementation of one",
                )
            },
            Self::ExpectFunctionNotPublic { function } => {
                format!(
                    "`{function:?}` is declared `#[expect]` and is not public: an expected \
                 function is a name another module implements",
                )
            },
            Self::ActualFunctionNotPublic { function } => {
                format!(
                    "`{function:?}` is declared `#[actual]` and is not public: the implementation \
                 of an expected function is the one a caller reaches",
                )
            },
            Self::BuiltinFunctionHasBody { function } => {
                format!(
                    "`{function:?}` is declared `#[builtin]`, and what a builtin does is the \
                 compiler's: it has no body here",
                )
            },
            Self::ExternAdt { adt } => {
                format!(
                    "`{adt:?}` is declared `#[extern]`, and the language has no external data \
                     types yet",
                )
            },
            Self::EntryAdt { adt } => {
                format!(
                    "`{adt:?}` is declared `#[entry]`, and an entry point is a function: \
                     a program does not begin in a data type",
                )
            },
            Self::EntryFunctionNotPublic { function } => {
                format!(
                    "`{function:?}` is declared `#[entry]` and is not public: an entry point is \
                     called from outside the module",
                )
            },
            Self::EntryFunctionNotWritten { function } => {
                format!(
                    "`{function:?}` is declared `#[entry]`, and an entry point is a function the \
                     program writes: this one is implemented elsewhere",
                )
            },
            Self::PublicFunctionWithoutResult { function } => {
                format!(
                    "`{function:?}` is public and does not declare the type of its result, \
                 which a caller of it depends on",
                )
            },
            Self::PublicParameterWithoutType {
                function,
                parameter,
            } => {
                let parameter = match parameter {
                    Some(name) => format!("its parameter `{name:?}`"),
                    // A parameter that binds no name --- the wildcard --- is not one a
                    // message can call by a name, and the span is where a reader looks.
                    None => "a parameter that binds no name".to_owned(),
                };

                format!(
                    "the public function `{function:?}` does not declare the type of \
                 {parameter}, which a caller of it depends on",
                )
            },
            Self::ImportOfDeclaredName { name, declaration } => {
                format!(
                    "the name `{name:?}` is imported and declared in this module as `{:?}`: \
                 a use of it means the declaration",
                    declaration.item,
                )
            },
            Self::LocalFunctionWithoutBody { name } => {
                format!(
                    "the function `{name:?}` is declared inside a body and declares no body of \
                 its own, and nothing else implements it",
                )
            },
            Self::LocalFunctionAttribute {
                function,
                attribute,
            } => {
                format!(
                    "the attribute `#[{attribute:?}]` is written on `{function:?}`, a function \
                 declared inside a body, and no attribute is read on one yet",
                )
            },
            Self::LocalFunctionVisibility { function } => {
                format!(
                    "`{function:?}` is declared inside a body and is public, and a function \
                 declared inside a body is not visible outside it",
                )
            },
            Self::LocalFunctionReadsOuterBinding { function, name } => {
                let read = match name {
                    Some(name) => {
                        format!("reads `{name:?}`, which is a binding of the body that declares it")
                    },
                    None => {
                        "reads the value a pipeline of the body that declares it passes".to_owned()
                    },
                };

                format!(
                    "`{function:?}` is declared inside a body and {read}: a function declared \
                 inside a body is given its own parameters only",
                )
            },
            Self::LocalItemNotRead { kind } => {
                format!(
                    "a `{}` declared inside a body is not read yet",
                    kind.keyword(),
                )
            },
            Self::DuplicateClassMember { class, name } => {
                format!("the class `{class:?}` declares the member `{name:?}` more than once")
            },
            Self::DuplicateImplMember {
                implementation,
                name,
            } => {
                format!(
                    "the impl `{implementation:?}` declares the member `{name:?}` more than once"
                )
            },
            Self::DuplicateTypeParameter { declaration, name } => {
                format!("`{declaration:?}` declares the type parameter `{name:?}` more than once")
            },
            Self::MemberVisibility { owner, member } => {
                format!(
                    "the member `{member:?}` of `{owner:?}` carries a visibility: a member is as \
                     visible as its owner"
                )
            },
            Self::MemberBodyNotRead { owner, member } => {
                format!("the body of `{member:?}` of `{owner:?}` is not read yet")
            },
            Self::ImplMemberWithoutBody {
                implementation,
                member,
            } => {
                format!("the method `{member:?}` of the impl `{implementation:?}` declares no body")
            },
            Self::ImplAssocWithoutEquation {
                implementation,
                member,
            } => {
                format!(
                    "the associated type `{member:?}` of the impl `{implementation:?}` declares \
                     no equation"
                )
            },
            Self::DuplicateRequired { class } => {
                format!("the class `{class:?}` declares its required members more than once")
            },
        }
    }
}

impl DiagKind for LoweringError {
    fn level(&self) -> Level {
        // A `private` on a constructor declared inside a body is the one modifier that says
        // nothing and helps nobody: the ADR asks it be a warning rather than an error
        // ([ADR-0035]).
        //
        // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        match self {
            Self::LocalPrivateConstructor { .. } | Self::LocalDeriveVisibility { .. } => {
                Level::Warning
            },
            _ => Level::Error,
        }
    }

    /// Lowering a module is the local half of name resolution ([ADR-0005][adr-0005]): what a
    /// module says about itself is resolved before another module is read, and what it says
    /// wrong is reported here rather than by the pass that follows.
    ///
    /// [adr-0005]: ../../docs/adr/0005-compiler-pipeline.md
    fn category(&self) -> Category {
        Category::Lowering
    }

    /// Two digits of the kind of the error, which stay the same however a message is worded.
    fn code(&self) -> &'static str {
        match self {
            Self::DuplicateName { .. } => "01",
            Self::UnknownAttribute { .. } => "02",
            Self::IntegerLiteralTooLarge { .. } => "03",
            Self::PathIsNotPlain { .. } => "04",
            Self::ExternFunctionHasBody { .. } => "05",
            Self::ExternAdt { .. } => "06",
            Self::ExpectFunctionHasBody { .. } => "54",
            Self::ActualFunctionWithoutBody { .. } => "55",
            Self::ExpectActualConflict { .. } => "56",
            Self::ExpectFunctionNotPublic { .. } => "57",
            Self::ActualFunctionNotPublic { .. } => "58",
            Self::PublicFunctionWithoutResult { .. } => "07",
            Self::PublicParameterWithoutType { .. } => "08",
            Self::BuiltinFunctionHasBody { .. } => "09",
            Self::ImportOfDeclaredName { .. } => "10",
            Self::RepeatedAttribute { .. } => "11",
            Self::DuplicateParameterName { .. } => "12",
            Self::UnknownEscape { .. } => "13",
            Self::ProjectWithTypeArguments { .. } => "14",
            Self::UnresolvedName { .. } => "15",
            Self::EntryAdt { .. } => "16",
            Self::EntryFunctionNotPublic { .. } => "17",
            Self::EntryFunctionNotWritten { .. } => "18",
            Self::LocalFunctionWithoutBody { .. } => "19",
            Self::LocalFunctionAttribute { .. } => "20",
            Self::LocalFunctionVisibility { .. } => "21",
            Self::LocalFunctionReadsOuterBinding { .. } => "22",
            Self::LocalItemNotRead { .. } => "23",
            Self::DuplicateConstructorName { .. } => "24",
            Self::DuplicateFieldLabel { .. } => "25",
            Self::ConstructorFieldRepeatsHeader { .. } => "26",
            Self::PositionalFieldWithoutAName { .. } => "27",
            Self::ConstructorNotCased { .. } => "28",
            Self::DuplicateDataParameter { .. } => "29",
            Self::NotAKind { .. } => "30",
            Self::DuplicateAliasParameter { .. } => "31",
            Self::DuplicateClassMember { .. } => "32",
            Self::DuplicateImplMember { .. } => "33",
            Self::DuplicateTypeParameter { .. } => "34",
            Self::MemberVisibility { .. } => "35",
            Self::MemberBodyNotRead { .. } => "36",
            Self::ImplMemberWithoutBody { .. } => "37",
            Self::ImplAssocWithoutEquation { .. } => "38",
            Self::DuplicateRequired { .. } => "39",
            Self::UnsupportedDerive { .. } => "40",
            Self::ImplArgumentNotAClass { .. } => "41",
            Self::ImplArgumentWithoutAName { .. } => "42",
            Self::ImplTypeHere { .. } => "43",
            Self::DeriveRaisesVisibility { .. } => "44",
            Self::LocalImplAttribute { .. } => "45",
            Self::LocalImplVisibility { .. } => "46",
            Self::LocalImplExplicit { .. } => "47",
            Self::LocalImplAlias { .. } => "48",
            Self::LocalDataAttribute { .. } => "50",
            Self::LocalDataVisibility { .. } => "51",
            Self::LocalPrivateConstructor { .. } => "52",
            Self::LocalDeriveVisibility { .. } => "53",
        }
    }
}

/// A lowering error, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweringDiag {
    error: LoweringError,
    span: Span,
}

impl LoweringDiag {
    /// An error at `span`.
    pub(crate) fn new(error: LoweringError, span: Span) -> Self {
        Self { error, span }
    }

    /// What lowering found.
    pub fn error(&self) -> &LoweringError {
        &self.error
    }

    /// Where it is.
    pub fn span(&self) -> Span {
        self.span
    }

    /// The diagnostic a host renders: the error, its kind, and where it is.
    pub fn to_diagnostic(&self) -> Diagnostic {
        Diagnostic::from_kind(&self.error, self.error.message()).with_primary(self.span, "")
    }
}

impl fmt::Display for LoweringDiag {
    /// The message of the error, headed by the range it is at.
    ///
    /// The file is [`LoweringDiag::span`] and not part of the text: a caller that renders what
    /// it lowered knows which file it asked about.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.span.range, self.error.message())
    }
}
