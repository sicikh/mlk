//! What a check found, and where it is.
//!
//! An error is a value, not a sentence: the facts are the types and the names the HIR knows, and
//! where the error is is a place in the HIR --- an expression, a pattern, or a type a declaration
//! writes. The driver turns that into a span with the ranges it holds for a host ([ADR-0009]).
//!
//! [ADR-0009]: ../../docs/adr/0009-pass-contract.md

use std::fmt;

use mlkc_diagnostics::{Category, DiagKind, Diagnostic, Level};
use mlkc_hir_def::{
    AliasLoc, ExprId, FunctionLoc, ItemLoc, ItemLocLike, Kind, Name, PatId, ResolveError,
    dump::TypePlace as DeclaredType,
};
use mlkc_hir_ty::{ClassApplication, RequiredType, Ty};
use mlkc_span::Span;

/// What a check could not do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeError {
    /// A top-level declaration does not write a type the first check needs.
    ///
    /// Every signature of a top-level declaration is written while a body is checked on its own:
    /// inferring a signature from a body would need an order between the bodies of a module
    /// ([ADR-0017]).
    ///
    /// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
    MissingType {
        /// The function whose signature is incomplete.
        function: FunctionLoc,
        /// Which parameter is not written, or `None` for the result.
        parameter: Option<usize>,
    },
    /// A member of a class or of an impl does not write a type its check needs.
    MissingMemberType {
        /// The member whose signature is incomplete.
        member: mlkc_hir_def::MemberLoc,
        /// Which parameter is not written, or `None` for the result.
        parameter: Option<usize>,
    },
    /// An impl omits a member of its class that the class requires.
    MissingImplMember {
        /// The impl that omits it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The member of the class that is not provided.
        member: Name,
    },
    /// An impl omits the equation of an associated type of its class.
    MissingAssocEquation {
        /// The impl that omits it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The associated type that has no equation.
        assoc: Name,
    },
    /// An impl declares a member the class does not have.
    ImplMemberNotInClass {
        /// The impl that declares it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The member the class does not have.
        member: Name,
    },
    /// An impl declares an equation for a type its class does not have as an associated type.
    ImplAssocNotInClass {
        /// The impl that declares it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The name the equation is written under.
        assoc: Name,
    },
    /// An impl provides the equation of a class alias, which is transparent and has none.
    ImplEquationForAlias {
        /// The impl that declares it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The alias the equation is written under.
        assoc: Name,
    },
    /// A member of an impl does not have the type the class declares.
    MemberTypeMismatch {
        /// The impl that declares the member.
        implementation: mlkc_hir_def::ImplLoc,
        /// The member whose type disagrees.
        member: Name,
        /// The type the class declares, with its parameters substituted.
        expected: Ty,
        /// The type the impl declares.
        found: Ty,
    },
    /// No impl discharges a goal.
    UnsatisfiedConstraint {
        /// The class application that was not discharged.
        goal: ClassApplication,
        /// The explicit impls that would have matched the goal, which search never offers.
        explicit: Vec<mlkc_hir_def::ImplLoc>,
        /// The impls whose heads matched but whose context failed, each with the goal that
        /// dropped it ([ADR-0037]).
        ///
        /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        dropped: Vec<(mlkc_hir_def::ImplLoc, ClassApplication)>,
    },
    /// More than one impl matches a goal, and no layer decides between them.
    AmbiguousConstraint {
        /// The class application that was not discharged.
        goal: ClassApplication,
        /// The impls that match, in the order the search read them.
        implementations: Vec<mlkc_hir_def::ImplLoc>,
        /// The impls declared in a `local` that match, by the names they are declared under.
        locals: Vec<Name>,
        /// How many constraint binders of the enclosing declaration match ([ADR-0037]).
        ///
        /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        binders: usize,
    },
    /// A name written where a type belongs denotes something else.
    NotAType {
        /// The name written where a type belongs.
        name: Name,
    },
    /// A name written where a value belongs denotes something else.
    NotAValue {
        /// The name written where a value belongs.
        name: Name,
    },
    /// A name is applied to type arguments, and the language has no generics yet.
    TypeArguments {
        /// The name the arguments are applied to.
        name: Name,
    },
    /// A name is written inside a type or a value, and the language has no members yet.
    NestedName {
        /// The name that is written inside something.
        name: Name,
    },
    /// A value is called, and it is not a function.
    NotCallable {
        /// The type of the value the call calls.
        found: Ty,
    },
    /// A call passes a number of arguments the function does not take.
    ArgumentCount {
        /// How many arguments the function takes.
        expected: usize,
        /// How many the call passes.
        found: usize,
    },
    /// A body binds a number of parameters other than the declaration takes.
    ParameterCount {
        /// How many parameters the declaration takes.
        expected: usize,
        /// How many the body binds.
        found: usize,
    },
    /// Two types that have to be one are two.
    TypeMismatch {
        /// The type a place expects.
        expected: Ty,
        /// The type of what is written there.
        found: Ty,
    },
    /// A type would contain itself.
    RecursiveType,
    /// A path of a body does not resolve: the module it names holds no such name, no module of
    /// the project is named by it, or a chain of re-exports returns to itself.
    ///
    /// The paths of the surface of a module are walked by its resolution, which reports what it
    /// finds; this is the check telling about a path a resolution does not read ([ADR-0016]).
    ///
    /// [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
    Unresolved {
        /// What the walk found wrong.
        error: ResolveError,
    },
    /// The check of a body found no type for the declaration that owns it.
    ///
    /// This is a bug of the input the driver assembled, and not of the module: the types of a
    /// module are resolved before its bodies are checked ([ADR-0017]).
    ///
    /// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
    MissingSignature,
    /// An integer literal does not fit the 31-bit representation of `Int` ([ADR-0018]).
    ///
    /// The range of a literal is the meaning of the type it is written with, so it is the check
    /// that reports it, and the construction of MIR reads it as an invariant.
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    IntOutOfRange {
        /// The literal as the module wrote it.
        value: i64,
    },
    /// Equality is applied to values whose type the language has no equality for yet.
    NoEquality {
        /// The type of the operands.
        ty: Ty,
    },
    /// A function declared inside a body does not write a type its check needs.
    ///
    /// A function declared inside a body is read the way a declaration of a module is: what
    /// a call of it takes and gives back is its signature, and inferring one from its body would
    /// need an order between the functions a `local` declares ([ADR-0017]).
    ///
    /// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
    LocalFunctionMissingType {
        /// The function, by the name it is declared under.
        function: Name,
        /// Which parameter is not written, or `None` for the result.
        parameter: Option<usize>,
    },
    /// The arms of a match do not cover every value of the type that is matched.
    ///
    /// A match on `Int` or `String` needs an arm that binds or ignores the value; a match on
    /// `Bool` needs both truth values, or such an arm, and a match on a data type needs every
    /// constructor of a closed type, or the wildcard an open type requires ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    NonExhaustiveMatch,
    /// A value has no field or total label of the name written.
    NoField {
        /// The type of the value the field is read from.
        ty: Ty,
        /// The name written.
        field: Name,
    },
    /// A pattern, or a call, supplies one field of a constructor twice.
    DuplicateField {
        /// The label written twice.
        name: Name,
    },
    /// A pattern supplies no subpattern for a field of the constructor it matches.
    MissingField {
        /// The label of the field, where it has one.
        name: Name,
    },
    /// A pattern or a call mixes positional and named arguments.
    MixedArguments,
    /// A `let` or a parameter is bound to a pattern that does not match every value.
    ///
    /// Only a wildcard, a binding, and a constructor pattern of a closed single-constructor
    /// type are irrefutable ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    RefutablePattern,
    /// A type constructor is applied to a number of arguments other than its arity.
    ///
    /// The written slots of an application number the declared arity exactly, and a partial
    /// application is written with `_` ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    TypeArity {
        /// The constructor the arguments are applied to.
        ty: Ty,
        /// How many arguments the constructor takes.
        expected: usize,
        /// How many the application supplies.
        found: usize,
    },
    /// A call writes more type arguments than the callee has type parameters ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    InstantiationArity {
        /// How many type parameters the callee declares.
        expected: usize,
        /// How many the list writes.
        found: usize,
    },
    /// A `?` closes an instantiation list, and omitting it says the same ([ADR-0034] §3.6).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    RedundantInference,
    /// A type of one kind is written where a type of another kind belongs ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    KindMismatch {
        /// The kind the place expects.
        expected: Kind,
        /// The kind of the type that is written there.
        found: Kind,
    },
    /// A type of kind `Type` is applied to type arguments, and only a type constructor can be.
    NotATypeConstructor {
        /// The type the arguments are applied to.
        ty: Ty,
    },
    /// An alias is applied to a number of arguments other than its arity ([ADR-0041]).
    ///
    /// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    AliasArity {
        /// The alias the arguments are applied to.
        alias: AliasLoc,
        /// How many parameters the alias declares.
        expected: usize,
        /// How many arguments the application supplies.
        found: usize,
    },
    /// An alias is expanded through itself, and an alias is not recursive ([ADR-0041]).
    ///
    /// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    AliasCycle {
        /// The alias that names itself.
        alias: AliasLoc,
    },
    /// A dictionary entry names neither a constraint binder in scope nor an impl ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    UnknownDictionaryEntry {
        /// The name the entry is written under.
        name: Name,
    },
    /// Two entries of one call fill the same binder ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    DuplicateDictionaryEntry {
        /// The binder the entries fill.
        binder: Name,
    },
    /// An entry supplies no dictionary the call or another entry asks for ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    UnusedDictionaryEntry {
        /// The name the entry is written under.
        name: Name,
    },
    /// An entry does not supply the dictionary its binder takes ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    DictionaryEntryMismatch {
        /// The name the entry is written under.
        name: Name,
        /// The goal the binder takes.
        goal: ClassApplication,
    },
    /// More than one entry of one list discharges a goal ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    AmbiguousDictionaryEntry {
        /// The goal the entries discharge.
        goal: ClassApplication,
        /// The entries that discharge it, in the order they are written.
        names: Vec<Name>,
    },
    /// The context of an explicit entry needs the entry itself, and an unguarded cycle is
    /// rejected ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    DictionaryEntryCycle {
        /// The goal that would read itself.
        goal: ClassApplication,
    },
    /// Two public searched impls of a class with associated types have unifiable heads
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    OverlappingImpls {
        /// The impl that was declared first.
        first: mlkc_hir_def::ImplLoc,
        /// The impl that overlaps it.
        second: mlkc_hir_def::ImplLoc,
    },
    /// A searched impl leaves a parameter of its head free ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    UncoveredImplParameter {
        /// The impl that leaves it free.
        implementation: mlkc_hir_def::ImplLoc,
        /// Which parameter of the impl is free, counted from the start of its declaration.
        parameter: usize,
    },
    /// An explicit impl is declared for a class with associated types ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    ExplicitImplWithAssociatedTypes {
        /// The explicit impl.
        implementation: mlkc_hir_def::ImplLoc,
    },
    /// An associated-type ascription is not written as a projection ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AscriptionNotAProjection,
    /// An associated-type ascription is about a goal no binder of the block holds ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AscribedGoalNotBound {
        /// The class application the ascription is about.
        goal: ClassApplication,
    },
    /// The impl a call supplies gives an associated type another equation than the one the
    /// callee's context ascribes ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AscribedEquationMismatch {
        /// The goal the impl was chosen for.
        goal: ClassApplication,
        /// The type the context ascribes.
        expected: Ty,
        /// The type the impl's equation gives.
        found: Ty,
    },
    /// The `required` formula of a class names a member the class does not have ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    RequiredNotAMember {
        /// The name the formula writes.
        name: Name,
    },
    /// The `required` formula of a class names a method that has no body, and such a method is
    /// always required ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    RedundantRequired {
        /// The name the formula writes.
        name: Name,
    },
    /// An impl provides too few members to satisfy the `required` formula of its class
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    UnsatisfiedRequired {
        /// The impl that does not satisfy the formula.
        implementation: mlkc_hir_def::ImplLoc,
        /// The formula the impl does not satisfy.
        formula: RequiredType,
    },
    /// A class names itself as a superclass, directly or through the superclasses of its
    /// superclasses ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    SuperclassCycle {
        /// The class on the cycle.
        class: Name,
    },
    /// An impl's context needs a goal that is no proper subterm of its head ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    ContextNotSubterm {
        /// The impl whose context needs it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The goal that is not smaller than the head.
        goal: ClassApplication,
    },
    /// A public impl lives in a module none of the types of its head belongs to ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    MisplacedImpl {
        /// The impl that is misplaced.
        implementation: mlkc_hir_def::ImplLoc,
    },
    /// A non-public impl carries equations and its head is not sealed to its scope
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    UnsealedPrivateImpl {
        /// The impl whose head is not sealed.
        implementation: mlkc_hir_def::ImplLoc,
    },
    /// A public impl mentions a type its readers cannot name ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    PrivateTypeInPublicImpl {
        /// The impl that mentions it.
        implementation: mlkc_hir_def::ImplLoc,
        /// The type that is not public.
        ty: Ty,
    },
    /// An `impl` type stands where no parameter hides its type, and opaque result types are
    /// deferred ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    ImplTypeHere,
    /// A goal still holds an inference variable at the end of the body ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    DeferredConstraint {
        /// The class application the body left open, with the mistakes its variables read as.
        goal: ClassApplication,
    },
    /// A call written through a class writes no dictionary for it, and search found none ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    ClassCallWithoutDictionary {
        /// The class the call names.
        class: Name,
        /// The method the call names.
        member: Name,
        /// The goal the class dictionary would discharge.
        goal: ClassApplication,
    },
    /// An impl declared in a `local` block is for a class with associated types ([ADR-0036]).
    ///
    /// Such an impl needs a head sealed to the body, which a local data type provides; local
    /// data is not read yet.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplOfAssociatedClass {
        /// The impl the declaration names.
        implementation: Name,
    },
    /// A member of an impl declared in a `local` block writes no type its check needs.
    LocalMemberMissingType {
        /// The impl the member belongs to.
        implementation: Name,
        /// The member whose signature is incomplete.
        member: Name,
        /// The parameter whose type is missing, or `None` for the result.
        parameter: Option<usize>,
    },
    /// An impl declared in a `local` block provides a member its class does not declare.
    LocalImplMemberNotInClass {
        /// The impl the member belongs to.
        implementation: Name,
        /// The member the class does not declare.
        member: Name,
    },
    /// A member of an impl declared in a `local` block does not have the type the class
    /// declares.
    LocalImplMemberTypeMismatch {
        /// The impl the member belongs to.
        implementation: Name,
        /// The member whose type disagrees.
        member: Name,
        /// The type the class declares, with the head's arguments substituted.
        expected: Ty,
        /// The type the member declares.
        found: Ty,
    },
    /// An impl declared in a `local` block omits a member the class requires.
    LocalImplMissingMember {
        /// The impl the member belongs to.
        implementation: Name,
        /// The member of the class that is not provided.
        member: Name,
    },
    /// A `local` block declares a name that is already visible at its position.
    ///
    /// The context namespace of a body is lexical, and shadowing it is forbidden: a local impl
    /// may not hide a constraint binder or a local impl of an enclosing scope, and two impls of
    /// one block may not share a name ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalNameShadowed {
        /// The name the declaration reuses.
        name: Name,
    },
    /// A `?` stands where no body writes the type ([ADR-0034] §3.6).
    ///
    /// A signature, a data field, a class or impl head, and an alias body are interface
    /// content, and an interface is a function of the text: only a type a body writes may
    /// leave a slot to inference.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    InferenceHere,
    /// A data type declared inside a `local` block leaves the block ([ADR-0035]).
    ///
    /// The block is the whole visibility of the data type: a value whose type names one cannot be
    /// what the block gives back, and a closure whose type names one cannot leave it either.
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    LocalDataEscapes {
        /// The data type.
        data: mlkc_hir_def::Name,
    },
    /// A local impl provides an associated type its class does not declare.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplAssocNotInClass {
        /// The impl.
        implementation: mlkc_hir_def::Name,
        /// The associated type.
        member: mlkc_hir_def::Name,
    },
    /// A local impl leaves an associated type of its class without an equation.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImplAssocWithoutEquation {
        /// The impl.
        implementation: mlkc_hir_def::Name,
        /// The associated type.
        member: mlkc_hir_def::Name,
    },
    /// A goal left to the end of the body has more than one split of the inferred constructor
    /// that an impl can serve ([ADR-0037] §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    AmbiguousSplit {
        /// The goal the split is for, where the application is tied to one.
        goal: Option<mlkc_hir_ty::ClassApplication>,
        /// The splits an impl of the goal serves.
        splits: Vec<mlkc_hir_ty::Ty>,
    },
    /// No impl of a goal left to the end of the body serves any split of the inferred
    /// constructor ([ADR-0037] §7.3).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    UnsatisfiedSplit {
        /// The goal the split is for.
        goal: mlkc_hir_ty::ClassApplication,
        /// The splits the equation allowed.
        splits: Vec<mlkc_hir_ty::Ty>,
    },
    /// The sides of an equation whose split was left open cannot be made equal.
    SplitMismatch {
        /// The data type the equation has on one side.
        expected: mlkc_hir_ty::Ty,
        /// The application the equation has on the other.
        found: mlkc_hir_ty::Ty,
    },
    /// The entry of an alias leaves a parameter of its target free ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AliasTargetNotDetermined {
        /// The target impl whose parameter is free.
        implementation: mlkc_hir_def::ImplLoc,
        /// Which parameter of the target is free, counted from its declaration.
        parameter: usize,
    },
    /// The entry of an alias supplies more dictionaries than its target's context binds
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AliasEntrySurplus {
        /// The alias whose entry has a surplus dictionary.
        implementation: mlkc_hir_def::ImplLoc,
    },
    /// A searched alias names a searched impl, and it would add a second candidate for the
    /// same head ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AliasOfSearchedImpl {
        /// The alias that names it.
        implementation: mlkc_hir_def::ImplLoc,
    },
    /// An alias is more visible than the impl it names ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AliasMoreVisibleThanTarget {
        /// The alias that is more visible.
        implementation: mlkc_hir_def::ImplLoc,
    },
    /// A private alias names a private impl of its own module, which is a duplicate
    /// ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    AliasOfPrivateImpl {
        /// The alias that repeats it.
        implementation: mlkc_hir_def::ImplLoc,
    },
}

impl TypeError {
    /// The message of the error, in one line.
    pub fn message(&self) -> String {
        match self {
            Self::MissingType {
                function,
                parameter: Some(index),
            } => {
                format!("`{function:?}` does not declare the type of its parameter #{index}")
            },
            Self::MissingType {
                function,
                parameter: None,
            } => format!("`{function:?}` does not declare the type of its result"),
            Self::MissingMemberType {
                member,
                parameter: Some(index),
            } => {
                format!(
                    "the member `{:?}` does not declare the type of its parameter #{index}",
                    member.name
                )
            },
            Self::MissingMemberType {
                member,
                parameter: None,
            } => {
                format!(
                    "the member `{:?}` does not declare the type of its result",
                    member.name
                )
            },
            Self::MissingImplMember {
                implementation,
                member,
            } => {
                format!("`{implementation:?}` omits the member `{member:?}` its class requires")
            },
            Self::MissingAssocEquation {
                implementation,
                assoc,
            } => {
                format!("`{implementation:?}` omits the equation of `{assoc:?}`")
            },
            Self::UnsatisfiedRequired {
                implementation,
                formula,
            } => {
                format!(
                    "`{implementation:?}` does not satisfy the `required` formula `{formula}` of \
                     its class"
                )
            },
            Self::SuperclassCycle { class } => {
                format!("the superclasses of `{class:?}` form a cycle")
            },
            Self::ContextNotSubterm {
                implementation,
                goal,
            } => {
                format!(
                    "the context of `{implementation:?}` needs `{goal}`, and its head has no such \
                     subterm"
                )
            },
            Self::MisplacedImpl { implementation } => {
                format!("`{implementation:?}` is public, and it lives in no module its head names")
            },
            Self::UnsealedPrivateImpl { implementation } => {
                format!(
                    "`{implementation:?}` is not public, carries equations, and its head names no \
                     type sealed to its module"
                )
            },
            Self::PrivateTypeInPublicImpl { implementation, ty } => {
                format!(
                    "the public impl `{implementation:?}` mentions the type `{ty}`, which is not \
                     public"
                )
            },
            Self::AliasTargetNotDetermined {
                implementation,
                parameter,
            } => {
                format!(
                    "the entry of an alias leaves parameter #{parameter} of `{implementation:?}` \
                     undetermined"
                )
            },
            Self::AliasEntrySurplus { implementation } => {
                format!(
                    "the entry of `{implementation:?}` supplies more dictionaries than its \
                     target's context binds"
                )
            },
            Self::AliasOfSearchedImpl { implementation } => {
                format!(
                    "`{implementation:?}` is searched, and it names a searched impl: another \
                     candidate for the head it declares"
                )
            },
            Self::AliasMoreVisibleThanTarget { implementation } => {
                format!(
                    "`{implementation:?}` is more visible than the impl it names, so a reader it \
                     reaches cannot reach the target"
                )
            },
            Self::AliasOfPrivateImpl { implementation } => {
                format!(
                    "`{implementation:?}` is private, and it names a private impl of its own \
                     module: a duplicate of the dictionary search already sees"
                )
            },
            Self::ImplTypeHere => {
                "a type is written with `impl`, and no parameter hides its type there".to_owned()
            },
            Self::DeferredConstraint { goal } => {
                format!("the goal `{goal}` is still open at the end of the body")
            },
            Self::ClassCallWithoutDictionary {
                class,
                member,
                goal,
            } => {
                format!("`{class:?}::{member:?}` has no dictionary for `{goal}`: search found none")
            },
            Self::LocalImplOfAssociatedClass { implementation } => {
                format!(
                    "`{implementation:?}` is declared in a `local`, and its class has associated \
                     types"
                )
            },
            Self::LocalMemberMissingType {
                implementation,
                member,
                parameter,
            } => {
                match parameter {
                    Some(index) => {
                        format!(
                            "the member `{member:?}` of the local impl `{implementation:?}` does \
                             not declare the type of its parameter #{index}"
                        )
                    },
                    None => {
                        format!(
                            "the member `{member:?}` of the local impl `{implementation:?}` does \
                             not declare the type of its result"
                        )
                    },
                }
            },
            Self::LocalImplMemberNotInClass {
                implementation,
                member,
            } => {
                format!(
                    "`{implementation:?}` is declared in a `local`, and it declares `{member:?}`, \
                     which its class does not have"
                )
            },
            Self::LocalImplMemberTypeMismatch {
                implementation,
                member,
                expected,
                found,
            } => {
                format!(
                    "the member `{member:?}` of the local impl `{implementation:?}` has the type \
                     `{found}`, and the class declares `{expected}`"
                )
            },
            Self::LocalImplMissingMember {
                implementation,
                member,
            } => {
                format!(
                    "`{implementation:?}` is declared in a `local`, and it omits the member \
                     `{member:?}` its class requires"
                )
            },
            Self::LocalNameShadowed { name } => {
                format!(
                    "`{name:?}` is declared in a `local`, and a name of an enclosing scope or of \
                     the same block is already visible here"
                )
            },
            Self::InferenceHere => {
                "`?` leaves a type to inference, and only a body may write one".to_owned()
            },
            Self::LocalDataEscapes { data } => {
                format!(
                    "the block gives back a value of `{data:?}`, which is declared inside it and \
                     cannot leave"
                )
            },
            Self::LocalImplAssocNotInClass {
                implementation,
                member,
            } => {
                format!(
                    "`{implementation:?}` is an impl declared in a `local`, and its class has no \
                     associated type `{member:?}`"
                )
            },
            Self::LocalImplAssocWithoutEquation {
                implementation,
                member,
            } => {
                format!(
                    "`{implementation:?}` is an impl declared in a `local`, and it gives no \
                     equation for `{member:?}`"
                )
            },
            Self::AmbiguousSplit { goal, splits } => {
                match goal {
                    Some(goal) => {
                        format!(
                            "`{goal}` is left to the end of the body, and more than one split of the \
                         inferred type constructor is served by an impl: {}",
                            splits_text(splits),
                        )
                    },
                    None => {
                        format!(
                            "the type constructor of an application is left open, and more than one \
                         split is served by an impl: {}",
                            splits_text(splits),
                        )
                    },
                }
            },
            Self::UnsatisfiedSplit { goal, splits } => {
                format!(
                    "no impl of `{goal}` serves any split of the inferred type constructor: {}",
                    splits_text(splits),
                )
            },
            Self::SplitMismatch { expected, found } => {
                format!("the split of the application `{found}` can never make it `{expected}`")
            },
            Self::ImplMemberNotInClass {
                implementation,
                member,
            } => {
                format!("`{implementation:?}` declares `{member:?}`, which its class does not have")
            },
            Self::ImplAssocNotInClass {
                implementation,
                assoc,
            } => {
                format!(
                    "`{implementation:?}` equates `{assoc:?}`, which is no associated type of its class"
                )
            },
            Self::ImplEquationForAlias {
                implementation,
                assoc,
            } => {
                format!(
                    "`{implementation:?}` equates `{assoc:?}`, which the class declares as an alias"
                )
            },
            Self::MemberTypeMismatch {
                implementation,
                member,
                expected,
                found,
            } => {
                format!(
                    "the member `{member:?}` of `{implementation:?}` has the type `{found}`, \
                     and the class declares `{expected}`"
                )
            },
            Self::UnsatisfiedConstraint {
                goal,
                explicit,
                dropped,
            } => {
                if !dropped.is_empty() {
                    format!(
                        "no usable impl of `{goal}` is in scope: {} impls matched but their \
                         context failed",
                        dropped.len(),
                    )
                } else if explicit.is_empty() {
                    format!("no impl of `{goal}` is in scope")
                } else {
                    format!(
                        "no searched impl of `{goal}` is in scope, and {} explicit impls would \
                         match",
                        explicit.len(),
                    )
                }
            },
            Self::AmbiguousConstraint {
                goal,
                implementations,
                locals,
                binders,
            } => {
                let mut sources: Vec<String> = implementations
                    .iter()
                    .map(|implementation| format!("the impl `{implementation:?}`"))
                    .collect();

                sources.extend(
                    locals
                        .iter()
                        .map(|name| format!("the local impl `{name:?}`")),
                );

                if *binders > 0 {
                    sources.push(format!("{binders} constraint binders"));
                }

                format!(
                    "more than one dictionary supplies `{goal}`: {}",
                    sources.join(", "),
                )
            },
            Self::NotAType { name } => {
                format!("the name `{name:?}` does not denote a type, and a type belongs here")
            },
            Self::NotAValue { name } => {
                format!("the name `{name:?}` does not denote a value, and a value belongs here")
            },
            Self::TypeArguments { name } => {
                format!("the name `{name:?}` is applied to type arguments")
            },
            Self::NestedName { name } => {
                format!("`{name:?}` is a name written inside something")
            },
            Self::NotCallable { found } => {
                format!("a value of type `{found}` is called, and a function is what a call calls")
            },
            Self::ArgumentCount { expected, found } => {
                format!(
                    "the function takes {}, and the call passes {}",
                    count(*expected, "argument"),
                    count(*found, "argument"),
                )
            },
            Self::ParameterCount { expected, found } => {
                format!(
                    "the declaration takes {}, and the body binds {}",
                    count(*expected, "parameter"),
                    count(*found, "parameter"),
                )
            },
            Self::TypeMismatch { expected, found } => {
                format!("a value of type `{found}` is where a value of type `{expected}` belongs")
            },
            Self::RecursiveType => "the type of the value would contain itself".to_owned(),
            Self::Unresolved { error } => error.message(),
            Self::MissingSignature => {
                "the body was checked without the type of the declaration that owns it, and the \
                 types of a module are resolved before its bodies are checked"
                    .to_owned()
            },
            Self::IntOutOfRange { value } => {
                format!("the integer literal `{value}` is outside the 31-bit range of `Int`")
            },
            Self::NoEquality { ty } => {
                format!("the language has no equality for two values of `{ty}` yet")
            },
            Self::LocalFunctionMissingType {
                function,
                parameter: Some(index),
            } => {
                format!(
                    "the function `{function:?}` is declared inside a body and does not declare \
                 the type of its parameter #{index}",
                )
            },
            Self::LocalFunctionMissingType {
                function,
                parameter: None,
            } => {
                format!(
                    "the function `{function:?}` is declared inside a body and does not declare \
                 the type of its result",
                )
            },
            Self::NonExhaustiveMatch => {
                "the arms of this match do not cover every value".to_owned()
            },
            Self::NoField { ty, field } => {
                format!("`{ty}` has no field or total label `{field:?}`")
            },
            Self::DuplicateField { name } => {
                format!("the field `{name:?}` is supplied twice")
            },
            Self::MissingField { name } => {
                format!("the field `{name:?}` is not supplied")
            },
            Self::MixedArguments => "this pattern mixes positional and named arguments".to_owned(),
            Self::RefutablePattern => {
                "this pattern does not match every value of its type".to_owned()
            },
            Self::TypeArity {
                ty,
                expected,
                found,
            } => {
                format!(
                    "the type `{ty}` takes {}, and the application supplies {}",
                    count(*expected, "type argument"),
                    count(*found, "type argument"),
                )
            },
            Self::InstantiationArity { expected, found } => {
                format!(
                    "the callee takes {}, and the instantiation writes {}",
                    count(*expected, "type parameter"),
                    count(*found, "type argument"),
                )
            },
            Self::RedundantInference => "a trailing `?` says what an omitted tail says".to_owned(),
            Self::KindMismatch { expected, found } => {
                format!("a type of kind `{found}` is where a type of kind `{expected}` belongs")
            },
            Self::NotATypeConstructor { ty } => {
                format!(
                    "`{ty}` is applied to type arguments, and only a type constructor takes them"
                )
            },
            Self::AliasArity {
                alias,
                expected,
                found,
            } => {
                format!(
                    "the alias `{alias:?}` takes {}, and the application supplies {}",
                    count(*expected, "type argument"),
                    count(*found, "type argument"),
                )
            },
            Self::AliasCycle { alias } => {
                format!("the alias `{alias:?}` is expanded through itself")
            },
            Self::UnknownDictionaryEntry { name } => {
                format!(
                    "`{name:?}` is neither a constraint binder in scope nor an impl, and a \
                     dictionary entry names one of them"
                )
            },
            Self::DuplicateDictionaryEntry { binder } => {
                format!("the binder `{binder:?}` is filled by more than one entry")
            },
            Self::UnusedDictionaryEntry { name } => {
                format!("the entry `{name:?}` supplies no dictionary the call asks for")
            },
            Self::DictionaryEntryMismatch { name, goal } => {
                format!("the entry `{name:?}` does not supply a dictionary of `{goal}`")
            },
            Self::AmbiguousDictionaryEntry { goal, names } => {
                format!(
                    "{} entries of one list supply `{goal}`: {}",
                    names.len(),
                    names
                        .iter()
                        .map(|name| format!("{name:?}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            },
            Self::DictionaryEntryCycle { goal } => {
                format!("the context of the entry that supplies `{goal}` needs the entry itself")
            },
            Self::OverlappingImpls { first, second } => {
                format!(
                    "`{second:?}` overlaps `{first:?}`, and the heads of the two impls of a class \
                     with associated types may not unify"
                )
            },
            Self::UncoveredImplParameter {
                implementation,
                parameter,
            } => {
                format!(
                    "`{implementation:?}` leaves its parameter #{parameter} free, and a searched \
                     impl covers every parameter of its head"
                )
            },
            Self::ExplicitImplWithAssociatedTypes { implementation } => {
                format!(
                    "`{implementation:?}` is explicit, and a class with associated types takes no \
                     explicit impl"
                )
            },
            Self::AscriptionNotAProjection => {
                "the left side of an associated-type equation is not a projection".to_owned()
            },
            Self::AscribedGoalNotBound { goal } => {
                format!("no binder of this block holds `{goal}`, and an equation is about a binder")
            },
            Self::AscribedEquationMismatch {
                goal,
                expected,
                found,
            } => {
                format!(
                    "the impl of `{goal}` gives the associated type `{found}`, and the context \
                     ascribes `{expected}`"
                )
            },
            Self::RequiredNotAMember { name } => {
                format!("the required formula names `{name:?}`, and the class has no such member")
            },
            Self::RedundantRequired { name } => {
                format!(
                    "the required formula names `{name:?}`, and a method without a body is \
                     required already"
                )
            },
        }
    }

    /// What a host writes under the place it marks, in a few words.
    ///
    /// The message is the headline of the error;
    /// the label is the part of it that belongs to the place,
    /// which is what an editor shows where the caret stands.
    pub fn label(&self) -> String {
        match self {
            Self::MissingType {
                parameter: Some(_), ..
            } => "the type of this parameter is not written".to_owned(),
            Self::MissingType {
                parameter: None, ..
            } => "the type of this result is not written".to_owned(),
            Self::MissingMemberType {
                parameter: Some(_), ..
            } => "the type of this parameter is not written".to_owned(),
            Self::MissingMemberType {
                parameter: None, ..
            } => "the type of this result is not written".to_owned(),
            Self::MissingImplMember { .. } => "this member is required".to_owned(),
            Self::MissingAssocEquation { .. } => "this equation is missing".to_owned(),
            Self::ImplMemberNotInClass { .. } => "the class has no such member".to_owned(),
            Self::ImplAssocNotInClass { .. } => "the class has no such associated type".to_owned(),
            Self::ImplEquationForAlias { .. } => "an alias takes no equation".to_owned(),
            Self::MemberTypeMismatch {
                expected, found, ..
            } => {
                format!("expected `{expected}`, found `{found}`")
            },
            Self::UnsatisfiedConstraint { .. } => "this constraint has no impl".to_owned(),
            Self::AmbiguousConstraint { .. } => "this constraint is ambiguous".to_owned(),
            Self::NotAType { .. } => "a type belongs here".to_owned(),
            Self::NotAValue { .. } => "a value belongs here".to_owned(),
            Self::TypeArguments { .. } => "a adt takes no arguments".to_owned(),
            Self::NestedName { .. } => "the language has no members yet".to_owned(),
            Self::NotCallable { found } => format!("`{found}` is not a function"),
            Self::ArgumentCount { expected, found } => {
                format!(
                    "expected {}, found {}",
                    count(*expected, "argument"),
                    count(*found, "argument"),
                )
            },
            Self::ParameterCount { expected, found } => {
                format!(
                    "expected {}, found {}",
                    count(*expected, "parameter"),
                    count(*found, "parameter"),
                )
            },
            Self::TypeMismatch { expected, found } => {
                format!("expected `{expected}`, found `{found}`")
            },
            Self::RecursiveType => "this type contains itself".to_owned(),
            Self::IntOutOfRange { .. } => "outside the range of `Int`".to_owned(),
            Self::NoEquality { .. } => "this type has no equality yet".to_owned(),
            Self::LocalFunctionMissingType {
                parameter: Some(_), ..
            } => "the type of this parameter is not written".to_owned(),
            Self::LocalFunctionMissingType {
                parameter: None, ..
            } => "the type of this result is not written".to_owned(),
            Self::Unresolved { .. }
            | Self::MissingSignature
            | Self::NonExhaustiveMatch
            | Self::MixedArguments
            | Self::RefutablePattern => String::new(),
            Self::NoField { field, .. } => format!("no field `{field:?}`"),
            Self::DuplicateField { .. } => "this field is supplied twice".to_owned(),
            Self::MissingField { .. } => "this field is not supplied".to_owned(),
            Self::TypeArity {
                expected, found, ..
            } => {
                format!(
                    "expected {}, found {}",
                    count(*expected, "type argument"),
                    count(*found, "type argument"),
                )
            },
            Self::InstantiationArity { expected, found } => {
                format!(
                    "expected {}, found {}",
                    count(*expected, "type parameter"),
                    count(*found, "type argument"),
                )
            },
            Self::RedundantInference => "this `?` is redundant".to_owned(),
            Self::KindMismatch { expected, found } => {
                format!("expected kind `{expected}`, found `{found}`")
            },
            Self::NotATypeConstructor { .. } => "this is not a type constructor".to_owned(),
            Self::AliasArity {
                expected, found, ..
            } => {
                format!(
                    "expected {}, found {}",
                    count(*expected, "type argument"),
                    count(*found, "type argument"),
                )
            },
            Self::AliasCycle { .. } => "this alias names itself".to_owned(),
            Self::UnknownDictionaryEntry { .. } => {
                "nothing of this name supplies a dictionary".to_owned()
            },
            Self::DuplicateDictionaryEntry { .. } => "this binder is filled twice".to_owned(),
            Self::UnusedDictionaryEntry { .. } => "this entry is never used".to_owned(),
            Self::DictionaryEntryMismatch { .. } => {
                "this entry does not supply the goal".to_owned()
            },
            Self::AmbiguousDictionaryEntry { .. } => {
                "more than one entry supplies this goal".to_owned()
            },
            Self::DictionaryEntryCycle { .. } => "this entry needs itself".to_owned(),
            Self::OverlappingImpls { .. } => "this impl overlaps another one".to_owned(),
            Self::UncoveredImplParameter { .. } => "this parameter is free".to_owned(),
            Self::ExplicitImplWithAssociatedTypes { .. } => {
                "an explicit impl is not allowed here".to_owned()
            },
            Self::AscriptionNotAProjection => "a projection belongs here".to_owned(),
            Self::AscribedGoalNotBound { .. } => "no binder holds this goal".to_owned(),
            Self::AscribedEquationMismatch {
                expected, found, ..
            } => {
                format!("expected `{expected}`, found `{found}`")
            },
            Self::RequiredNotAMember { .. } => "the class has no such member".to_owned(),
            Self::RedundantRequired { .. } => "this method is required already".to_owned(),
            Self::UnsatisfiedRequired { .. } => {
                "no alternative of this formula is satisfied".to_owned()
            },
            Self::SuperclassCycle { .. } => "this class is on the cycle".to_owned(),
            Self::ContextNotSubterm { .. } => "this goal is not smaller than the head".to_owned(),
            Self::MisplacedImpl { .. } => {
                "this impl is next to none of the types it names".to_owned()
            },
            Self::UnsealedPrivateImpl { .. } => "this head is not sealed".to_owned(),
            Self::PrivateTypeInPublicImpl { .. } => {
                "this type is not as visible as the impl".to_owned()
            },
            Self::AliasTargetNotDetermined { .. } => "this parameter is free".to_owned(),
            Self::AliasEntrySurplus { .. } => "this dictionary has no binder".to_owned(),
            Self::AliasOfSearchedImpl { .. } => "this alias adds a candidate".to_owned(),
            Self::AliasMoreVisibleThanTarget { .. } => {
                "this alias is more visible than its target".to_owned()
            },
            Self::AliasOfPrivateImpl { .. } => "this alias repeats a private impl".to_owned(),
            Self::ImplTypeHere => "this type stands in no parameter".to_owned(),
            Self::DeferredConstraint { .. } => "this constraint is not discharged".to_owned(),
            Self::ClassCallWithoutDictionary { .. } => "this call needs a dictionary".to_owned(),
            Self::LocalImplOfAssociatedClass { .. } => {
                "a local impl of an associated-type class needs a local data type".to_owned()
            },
            Self::LocalMemberMissingType { .. } => "this member writes no type".to_owned(),
            Self::LocalImplMemberNotInClass { .. } => {
                "the class does not declare this member".to_owned()
            },
            Self::LocalImplMemberTypeMismatch { .. } => {
                "the types disagree with the class".to_owned()
            },
            Self::LocalImplMissingMember { .. } => "the class requires this member".to_owned(),
            Self::LocalNameShadowed { .. } => "the name is already visible here".to_owned(),
            Self::InferenceHere => "a type belongs here".to_owned(),
            Self::LocalDataEscapes { .. } => "the data type cannot leave the block".to_owned(),
            Self::LocalImplAssocNotInClass { .. } => {
                "the class has no such associated type".to_owned()
            },
            Self::LocalImplAssocWithoutEquation { .. } => "this equation is missing".to_owned(),
            Self::AmbiguousSplit { .. } => "more than one split is served".to_owned(),
            Self::UnsatisfiedSplit { .. } => "no split is served".to_owned(),
            Self::SplitMismatch { .. } => "the application cannot be the type".to_owned(),
        }
    }

    /// What the error has to add beyond the place it is at: a reason, a hint, a next step.
    pub fn notes(&self) -> Vec<String> {
        match self {
            Self::MissingType { .. } => {
                vec![
                    "the first check does not infer the signature of a top-level function: every \
                 top-level declaration writes its types, and inference of them is deferred"
                        .to_owned(),
                ]
            },
            Self::TypeArguments { .. } => {
                vec!["the language has no generics yet".to_owned()]
            },
            Self::IntOutOfRange { .. } => {
                vec!["`Int` is limited to 31 bits until boxed integers are designed".to_owned()]
            },
            Self::NoEquality { .. } => {
                vec!["`Int` and `Bool` are the types with equality for now".to_owned()]
            },
            Self::LocalFunctionMissingType { .. } => {
                vec![
                    "a function declared inside a body writes its types, the way a declaration \
                 of a module does, and inference of them is deferred"
                        .to_owned(),
                ]
            },
            Self::OverlappingImpls { .. } => {
                vec![
                    "a class with associated types needs one canonical equation per projection, \
                     so its public searched impls may not overlap"
                        .to_owned(),
                ]
            },
            Self::UncoveredImplParameter { .. } => {
                vec![
                    "a parameter is free when every occurrence of it in the head is bare: a \
                     searched impl covers each of its parameters with a constructor or a lambda"
                        .to_owned(),
                ]
            },
            Self::ExplicitImplWithAssociatedTypes { .. } => {
                vec![
                    "two explicit impls could give one projection different equations, so the \
                     compiler takes no explicit impl for such a class"
                        .to_owned(),
                ]
            },
            Self::AscriptionNotAProjection => {
                vec![
                    "a constraint block ascribes an associated type as `Class::Assoc[args] = Ty`, \
                     and the left side names the projection"
                        .to_owned(),
                ]
            },
            Self::AscribedGoalNotBound { .. } => {
                vec![
                    "the subject of an equation is the class application of a binder written in \
                     the same block"
                        .to_owned(),
                ]
            },
            Self::AscribedEquationMismatch { .. } => {
                vec![
                    "a caller must supply an impl whose equation is the one the context \
                     ascribes"
                        .to_owned(),
                ]
            },
            Self::UnsatisfiedConstraint {
                explicit, dropped, ..
            } => {
                let mut notes: Vec<String> = dropped
                    .iter()
                    .map(|(implementation, goal)| {
                        format!(
                            "`{implementation:?}` matches, but its context needs `{goal}`, \
                             which has no impl"
                        )
                    })
                    .collect();

                notes.extend(explicit.iter().filter_map(|implementation| {
                    implementation.name().map(|name| {
                        format!(
                            "`{name:?}` is explicit, and a call passes it as an entry: \
                             `{{{name:?}}}`"
                        )
                    })
                }));

                notes
            },
            Self::RequiredNotAMember { .. } => {
                vec![
                    "the required formula is a formula over the methods the class declares"
                        .to_owned(),
                ]
            },
            Self::RedundantRequired { .. } => {
                vec![
                    "naming it is redundant: a method without a body is always required".to_owned(),
                ]
            },
            Self::SuperclassCycle { .. } => {
                vec![
                    "a class may not name itself, directly or through the superclasses of its \
                     superclasses"
                        .to_owned(),
                ]
            },
            Self::ContextNotSubterm { .. } => {
                vec![
                    "a context argument is a parameter of the impl or a proper subterm of an \
                     argument of its head, and the subterm order makes context reduction \
                     terminate"
                        .to_owned(),
                ]
            },
            Self::MisplacedImpl { .. } => {
                vec![
                    "a public impl lives next to the class, next to the implemented type, or next \
                     to a type used as a parameter"
                        .to_owned(),
                ]
            },
            Self::UnsealedPrivateImpl { .. } => {
                vec![
                    "a non-public impl may carry equations only when its head mentions a type \
                     invisible outside its module, so that no public type depends on the equation"
                        .to_owned(),
                ]
            },
            Self::PrivateTypeInPublicImpl { .. } => {
                vec![
                    "a public impl's head, context, and equations are part of the interface, and \
                     every type they mention must be public too"
                        .to_owned(),
                ]
            },
            Self::AliasTargetNotDetermined { .. } => {
                vec![
                    "an entry instantiates its target's parameters with its `[]` list, or reads \
                     them from the head the alias and the target share"
                        .to_owned(),
                ]
            },
            Self::AliasEntrySurplus { .. } => {
                vec!["the context of the target declares the binders its entry fills".to_owned()]
            },
            Self::AliasOfSearchedImpl { .. } => {
                vec![
                    "only a public alias of an explicit impl is searched: a searched target is \
                     found by type, and the alias would be a second answer"
                        .to_owned(),
                ]
            },
            Self::AliasMoreVisibleThanTarget { .. } => {
                vec![
                    "an alias may not be more visible than its target, and a public alias of \
                     an explicit impl is the way a public dictionary is published"
                        .to_owned(),
                ]
            },
            Self::AliasOfPrivateImpl { .. } => {
                vec![
                    "a private alias is for a target search cannot see from here, or for an \
                     explicit impl the alias opts into search"
                        .to_owned(),
                ]
            },
            Self::ImplTypeHere => {
                vec![
                    "an `impl` argument hides the type of a parameter, and an opaque result \
                     type is not written yet"
                        .to_owned(),
                ]
            },
            Self::DeferredConstraint { .. } => {
                vec![
                    "there is no defaulting: a type the call left open must be fixed by the \
                     body"
                        .to_owned(),
                ]
            },
            Self::ClassCallWithoutDictionary { .. } => {
                vec![
                    "a dictionary for the class may be written first in the call's `{}` list: \
                     `C::m{d}(args)`; a method written through its class is a call, not a value"
                        .to_owned(),
                ]
            },
            Self::LocalImplOfAssociatedClass { .. } => {
                vec![
                    "the head of a local impl of an associated-type class must be sealed to the \
                     body, and only a local data type is not nameable outside it"
                        .to_owned(),
                ]
            },
            Self::LocalImplMemberNotInClass { .. }
            | Self::LocalImplMemberTypeMismatch { .. }
            | Self::LocalImplMissingMember { .. }
            | Self::LocalMemberMissingType { .. }
            | Self::LocalNameShadowed { .. }
            | Self::LocalImplAssocNotInClass { .. }
            | Self::LocalImplAssocWithoutEquation { .. }
            | Self::SplitMismatch { .. }
            | Self::InferenceHere => Vec::new(),
            Self::AmbiguousSplit { .. } | Self::UnsatisfiedSplit { .. } => {
                vec![
                    "a caller names the dictionary, or writes the instantiation, to choose the \
                     split"
                        .to_owned(),
                ]
            },
            Self::UnsatisfiedRequired { .. } => {
                vec![
                    "a `required` formula is lexical: `(eq | neq)` demands at least one of \
                     `eq`, `neq`, and `eq, neq` demands both"
                        .to_owned(),
                ]
            },
            _ => Vec::new(),
        }
    }
}

/// The splits of a flexible goal, as a reader reads them: `A`, `B`, or `C`.
fn splits_text(splits: &[mlkc_hir_ty::Ty]) -> String {
    if splits.is_empty() {
        return "none".to_owned();
    }

    splits
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A count and the word it counts, in the number the count is: `1 argument`, `2 arguments`.
fn count(count: usize, thing: &str) -> String {
    if count == 1 {
        format!("{count} {thing}")
    } else {
        format!("{count} {thing}s")
    }
}

impl DiagKind for TypeError {
    fn level(&self) -> Level {
        match self {
            Self::RedundantRequired { .. } | Self::RedundantInference => Level::Warning,
            _ => Level::Error,
        }
    }

    /// Checking types is the stage after name resolution ([ADR-0005]).
    ///
    /// [ADR-0005]: ../../docs/adr/0005-compiler-pipeline.md
    fn category(&self) -> Category {
        Category::TypeChecker
    }

    /// Two digits of the kind of the error, which stay the same however a message is worded.
    fn code(&self) -> &'static str {
        match self {
            Self::MissingType { .. } => "01",
            Self::MissingMemberType { .. } => "28",
            Self::MissingImplMember { .. } => "29",
            Self::MissingAssocEquation { .. } => "30",
            Self::ImplMemberNotInClass { .. } => "31",
            Self::ImplAssocNotInClass { .. } => "32",
            Self::ImplEquationForAlias { .. } => "33",
            Self::MemberTypeMismatch { .. } => "34",
            Self::UnsatisfiedConstraint { .. } => "35",
            Self::AmbiguousConstraint { .. } => "36",
            Self::NotAType { .. } => "02",
            Self::NotAValue { .. } => "03",
            Self::TypeArguments { .. } => "04",
            Self::NestedName { .. } => "05",
            Self::NotCallable { .. } => "06",
            Self::ArgumentCount { .. } => "07",
            Self::ParameterCount { .. } => "08",
            Self::TypeMismatch { .. } => "09",
            Self::RecursiveType => "10",
            Self::Unresolved { .. } => "11",
            Self::MissingSignature => "12",
            Self::IntOutOfRange { .. } => "13",
            Self::NoEquality { .. } => "14",
            Self::LocalFunctionMissingType { .. } => "15",
            Self::NonExhaustiveMatch => "17",
            Self::NoField { .. } => "18",
            Self::DuplicateField { .. } => "19",
            Self::MissingField { .. } => "20",
            Self::MixedArguments => "21",
            Self::RefutablePattern => "22",
            Self::TypeArity { .. } => "23",
            Self::InstantiationArity { .. } => "79",
            Self::RedundantInference => "80",
            Self::KindMismatch { .. } => "24",
            Self::NotATypeConstructor { .. } => "25",
            Self::AliasArity { .. } => "26",
            Self::AliasCycle { .. } => "27",
            Self::UnknownDictionaryEntry { .. } => "37",
            Self::DuplicateDictionaryEntry { .. } => "38",
            Self::UnusedDictionaryEntry { .. } => "39",
            Self::DictionaryEntryMismatch { .. } => "41",
            Self::AmbiguousDictionaryEntry { .. } => "42",
            Self::DictionaryEntryCycle { .. } => "43",
            Self::OverlappingImpls { .. } => "44",
            Self::UncoveredImplParameter { .. } => "45",
            Self::ExplicitImplWithAssociatedTypes { .. } => "46",
            Self::AscriptionNotAProjection => "47",
            Self::AscribedGoalNotBound { .. } => "48",
            Self::AscribedEquationMismatch { .. } => "49",
            Self::RequiredNotAMember { .. } => "50",
            Self::RedundantRequired { .. } => "51",
            Self::UnsatisfiedRequired { .. } => "52",
            Self::SuperclassCycle { .. } => "53",
            Self::ContextNotSubterm { .. } => "54",
            Self::MisplacedImpl { .. } => "55",
            Self::UnsealedPrivateImpl { .. } => "56",
            Self::PrivateTypeInPublicImpl { .. } => "57",
            Self::AliasTargetNotDetermined { .. } => "58",
            Self::AliasEntrySurplus { .. } => "59",
            Self::AliasOfSearchedImpl { .. } => "60",
            Self::AliasMoreVisibleThanTarget { .. } => "61",
            Self::AliasOfPrivateImpl { .. } => "62",
            Self::ImplTypeHere => "63",
            Self::DeferredConstraint { .. } => "64",
            Self::ClassCallWithoutDictionary { .. } => "65",
            Self::LocalImplOfAssociatedClass { .. } => "66",
            Self::LocalMemberMissingType { .. } => "67",
            Self::LocalImplMemberNotInClass { .. } => "68",
            Self::LocalImplMemberTypeMismatch { .. } => "69",
            Self::LocalImplMissingMember { .. } => "70",
            Self::LocalNameShadowed { .. } => "71",
            Self::InferenceHere => "72",
            Self::LocalDataEscapes { .. } => "73",
            Self::LocalImplAssocNotInClass { .. } => "74",
            Self::LocalImplAssocWithoutEquation { .. } => "75",
            Self::AmbiguousSplit { .. } => "76",
            Self::UnsatisfiedSplit { .. } => "77",
            Self::SplitMismatch { .. } => "78",
        }
    }
}

/// Where a check error is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypePlace {
    /// An expression of a body.
    Expr(ExprId),
    /// A pattern of a body.
    Pat(PatId),
    /// An entity of a module as a whole, such as the body of a declaration.
    Entity(ItemLoc),
    /// A type a declaration writes: the entity, and which type of it.
    Declared {
        /// The declaration the type is written in.
        item: ItemLoc,
        /// Which type of the declaration it is.
        place: DeclaredType,
    },
}

impl TypePlace {
    /// The expression the place is, if it is one.
    pub fn expr(&self) -> Option<ExprId> {
        match self {
            Self::Expr(id) => Some(*id),
            _ => None,
        }
    }

    /// The pattern the place is, if it is one.
    pub fn pat(&self) -> Option<PatId> {
        match self {
            Self::Pat(id) => Some(*id),
            _ => None,
        }
    }

    /// The entity the place is in, if it is in one.
    pub fn item(&self) -> Option<&ItemLoc> {
        match self {
            Self::Expr(_) | Self::Pat(_) => None,
            Self::Entity(item) | Self::Declared { item, .. } => Some(item),
        }
    }

    /// Which type of the entity the place is, if it is a type a declaration writes.
    pub fn declared(&self) -> Option<DeclaredType> {
        match self {
            Self::Declared { place, .. } => Some(*place),
            _ => None,
        }
    }
}

/// A check error, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeDiag {
    error: TypeError,
    place: TypePlace,
}

impl TypeDiag {
    /// An error at `place`.
    pub(crate) fn new(error: TypeError, place: TypePlace) -> Self {
        Self { error, place }
    }

    /// What the check found.
    pub fn error(&self) -> &TypeError {
        &self.error
    }

    /// Where it is.
    pub fn place(&self) -> &TypePlace {
        &self.place
    }

    /// The diagnostic a host renders: the error, its kind, the span of the place, and the words
    /// that belong under it.
    ///
    /// The span is the driver's: a pass knows the HIR and not the file, and where a node of the
    /// HIR is written is what the driver holds ([ADR-0009]).
    ///
    /// [ADR-0009]: ../../docs/adr/0009-pass-contract.md
    pub fn to_diagnostic(&self, span: Span) -> Diagnostic {
        self.to_diagnostic_with(span, self.error.message())
    }

    /// The diagnostic a host renders, with the message the caller reads the error by.
    ///
    /// A check of a body walks the paths of the body itself, and a name a walk could not find
    /// may be a name a module keeps to itself: the driver tells that by rendering the error with
    /// the message of the look rather than the message of the walk ([ADR-0017]).
    ///
    /// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
    pub fn to_diagnostic_with(&self, span: Span, message: impl Into<String>) -> Diagnostic {
        let mut diagnostic =
            Diagnostic::from_kind(&self.error, message).with_primary(span, self.error.label());

        for note in self.error.notes() {
            diagnostic = diagnostic.with_note(note);
        }

        diagnostic
    }
}

impl fmt::Display for TypeDiag {
    /// The message of the error, headed by where it is.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.place {
            TypePlace::Expr(id) => {
                write!(f, "expr #{}: {}", id.into_raw(), self.error.message())
            },
            TypePlace::Pat(id) => {
                write!(f, "pat #{}: {}", id.into_raw(), self.error.message())
            },
            TypePlace::Entity(item) => write!(f, "{item:?}: {}", self.error.message()),
            TypePlace::Declared { item, place } => {
                write!(f, "{item:?} [{place:?}]: {}", self.error.message())
            },
        }
    }
}
