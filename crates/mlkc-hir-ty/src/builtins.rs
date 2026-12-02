//! The data types the language itself declares.
//!
//! `Int`, `Unit`, `String`, and `Bool` are not special syntax: the standard library declares
//! them with `#[builtin]`, and what makes them the data types of the language is that a
//! compiler hands their [`EntityLoc`]s to the stages that have to treat them specially --- the
//! check that types a literal, the lowering that chooses a MIR primitive, and the back end that
//! chooses a representation ([ADR-0017][adr-0017], [ADR-0018][adr-0018]).
//!
//! Holding them here rather than in one of those stages is what keeps the stages from each
//! looking a data type up on their own: a caller reads them once, off the module that declares
//! them, and hands the same value to every stage. An entity compared by its [`EntityLoc`] is
//! compared by identity, so a stage never matches on a name ([ADR-0010][adr-0010]).
//!
//! [adr-0010]: ../../docs/adr/0010-stable-entity-identity.md
//! [adr-0017]: ../../docs/adr/0017-resolved-types.md
//! [adr-0018]: ../../docs/adr/0018-values-as-words.md

use mlkc_hir_def::{AdtLoc, EntityLoc, FunctionLoc};

/// The data types of the language, and the functions the compiler implements itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Builtins {
    int: EntityLoc<AdtLoc>,
    unit: EntityLoc<AdtLoc>,
    string: EntityLoc<AdtLoc>,
    boolean: EntityLoc<AdtLoc>,
    functions: BuiltinFunctions,
}

/// The operations over strings the compiler implements, named the way the library declares them
/// ([ADR-0018], [ADR-0039]).
///
/// A declaration is what puts the name of one in the scope of a module; the entity is what the
/// compiler reads a call by, so no stage matches on a name ([ADR-0010]).
///
/// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuiltinFunctions {
    string_eq: Option<EntityLoc<FunctionLoc>>,
    string_append: Option<EntityLoc<FunctionLoc>>,
    int_to_string: Option<EntityLoc<FunctionLoc>>,
    string_quoted: Option<EntityLoc<FunctionLoc>>,
}

/// One operation the compiler implements for a builtin function ([ADR-0018]).
///
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BuiltinFunction {
    /// `string-eq`: whether two strings have the same bytes.
    StringEq,
    /// `string-append`: one string followed by another.
    StringAppend,
    /// `int-to-string`: the decimal text of an immediate.
    IntToString,
    /// `string-quoted`: the spelling of a string, quoted and escaped.
    StringQuoted,
}

impl BuiltinFunctions {
    /// The functions the library declares, in the order it declares them.
    pub fn new(
        string_eq: EntityLoc<FunctionLoc>,
        string_append: EntityLoc<FunctionLoc>,
        int_to_string: EntityLoc<FunctionLoc>,
        string_quoted: EntityLoc<FunctionLoc>,
    ) -> Self {
        Self {
            string_eq: Some(string_eq),
            string_append: Some(string_append),
            int_to_string: Some(int_to_string),
            string_quoted: Some(string_quoted),
        }
    }

    /// What the entity is an operation of, if it is one of the builtins.
    pub fn get(&self, entity: &EntityLoc<FunctionLoc>) -> Option<BuiltinFunction> {
        if self.string_eq.as_ref() == Some(entity) {
            Some(BuiltinFunction::StringEq)
        } else if self.string_append.as_ref() == Some(entity) {
            Some(BuiltinFunction::StringAppend)
        } else if self.int_to_string.as_ref() == Some(entity) {
            Some(BuiltinFunction::IntToString)
        } else if self.string_quoted.as_ref() == Some(entity) {
            Some(BuiltinFunction::StringQuoted)
        } else {
            None
        }
    }
}

impl Builtins {
    /// The data types of the language, in the order the standard library declares them: `Int`,
    /// `Unit`, `String`, and `Bool`.
    pub fn new(
        int: EntityLoc<AdtLoc>,
        unit: EntityLoc<AdtLoc>,
        string: EntityLoc<AdtLoc>,
        boolean: EntityLoc<AdtLoc>,
    ) -> Self {
        Self {
            int,
            unit,
            string,
            boolean,
            functions: BuiltinFunctions::default(),
        }
    }

    /// The builtins with the functions the compiler implements.
    pub fn with_functions(mut self, functions: BuiltinFunctions) -> Self {
        self.functions = functions;
        self
    }

    /// The functions the compiler implements.
    pub fn functions(&self) -> &BuiltinFunctions {
        &self.functions
    }

    /// The data type `Int`.
    pub fn int(&self) -> &EntityLoc<AdtLoc> {
        &self.int
    }

    /// The data type `Unit`.
    pub fn unit(&self) -> &EntityLoc<AdtLoc> {
        &self.unit
    }

    /// The data type `String`.
    pub fn string(&self) -> &EntityLoc<AdtLoc> {
        &self.string
    }

    /// The data type `Bool`.
    pub fn boolean(&self) -> &EntityLoc<AdtLoc> {
        &self.boolean
    }
}
