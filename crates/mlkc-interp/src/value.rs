//! A word of the language, as the interpreter holds it.
//!
//! A word is uniform ([ADR-0018][adr-0018]): every value the language has is one, and how it is
//! tagged is a property of the back end, not of the meaning. What the interpreter holds is the
//! kind the word has, because the operations of MIR ask for one: arithmetic reads an immediate,
//! a branch reads a condition.
//!
//! [adr-0018]: ../../docs/adr/0018-values-as-words.md

use std::sync::Arc;

use mlkc_hir_def::AdtRef;
use mlkc_mir::FunctionLoc;

/// One word.
///
/// The variants are the kinds the language can have of a word today; a structure joins this
/// enum when the language reads a field ([ADR-0018]).
///
/// [adr-0018]: ../../docs/adr/0018-values-as-words.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A signed 31-bit integer, the payload of an `i31`.
    Int(i32),
    /// A boolean.
    Bool(bool),
    /// The unit value.
    Unit,
    /// A string, as the bytes of its text ([ADR-0018]).
    ///
    /// The WASM back end holds a string as a GC array of bytes, and the interpreter holds the
    /// text; what the two agree on is the value, which is what a run compares.
    ///
    /// [adr-0018]: ../../docs/adr/0018-values-as-words.md
    String(Arc<str>),
    /// A closure: the code of a lambda, and the words it captured ([ADR-0026][adr-0026]).
    ///
    /// [adr-0026]: ../../docs/adr/0026-closure-representation.md
    Closure(Arc<Closure>),
    /// A data value: the constructor it was built with and its full fields
    /// ([ADR-0040][adr-0040]).
    ///
    /// The interpreter holds the constructor and the fields and not the representation the
    /// back end chooses, which is why a tag test is a comparison here.
    ///
    /// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    Data(Arc<DataValue>),
    /// A dictionary: its fields, the superclass dictionaries first and then the methods
    /// ([ADR-0040][adr-0040]).
    ///
    /// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    Dictionary(Arc<Vec<Value>>),
}

/// A data value as the interpreter holds it ([ADR-0040][adr-0040]).
///
/// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataValue {
    /// The data type the value belongs to ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    pub data: AdtRef,
    /// The constructor, by its place in the declaration.
    pub constructor: u32,
    /// The full fields, in declaration order.
    pub fields: Vec<Value>,
}

/// The code of a lambda and the words it captured, which is what a closure is ([ADR-0026]).
///
/// A lambda is a function of the module ([ADR-0019][adr-0019]): the code is addressed by the
/// function it is, and the words are what `Rvalue::Capture` reads when the code runs.
///
/// [adr-0019]: ../../docs/adr/0019-mir.md
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closure {
    /// The function the closure is code of.
    pub function: FunctionLoc,
    /// The captured words, in the order the closure was created.
    pub captures: Vec<Value>,
}

impl Value {
    /// The payload of the immediate the word is, if it is one.
    ///
    /// This is the value `i31.get_s` reads in the WASM back end, and it is what an operator
    /// over immediates computes with: a boolean is `0` or `1`, and the unit is `0`.
    pub fn immediate(&self) -> Option<i32> {
        match self {
            Self::Int(value) => Some(*value),
            Self::Bool(value) => Some(i32::from(*value)),
            Self::Unit => Some(0),
            // A closure, a data value, a string, and a dictionary are references: they are not
            // immediates, whatever they carry.
            Self::Closure(_) | Self::Data(_) | Self::String(_) | Self::Dictionary(_) => None,
        }
    }

    /// Whether the word is the true boolean, the way a branch reads one.
    ///
    /// The condition of a branch is a word of the language: the WASM back end reads it with
    /// `i31.get_s` and tests it against zero, and so does the interpreter.
    pub fn truth(&self) -> bool {
        self.immediate().is_some_and(|payload| payload != 0)
    }
}
