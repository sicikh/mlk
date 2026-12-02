//! What an expected declaration is implemented by.
//!
//! A function declared `#[expect]` is a name of an interface: a caller checks against the
//! signature the declaration writes, and the body that runs is the one the project pairs with
//! the declaration. The pairing belongs to the project rather than to the text of a module, so a
//! platform is chosen by which modules a host records, and a change of platform invalidates the
//! bodies that call an expected name without touching a parse.
//!
//! A value of this type is read by the construction of MIR: a call of an expected function is
//! lowered to a call of the actual function, and every stage after the lowering sees the body
//! that runs.

use std::collections::BTreeMap;

use mlkc_hir_def::BodyEntityLoc;

/// The function that implements every expected declaration of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Actuals {
    /// The actual function of every expected one.
    actuals: BTreeMap<BodyEntityLoc, BodyEntityLoc>,
}

impl Actuals {
    /// The actual functions, by the expected declaration each implements.
    pub fn new(actuals: BTreeMap<BodyEntityLoc, BodyEntityLoc>) -> Self {
        Self { actuals }
    }

    /// The function that implements `expected`, if the project pairs one with it.
    pub fn actual_of(&self, expected: &BodyEntityLoc) -> Option<&BodyEntityLoc> {
        self.actuals.get(expected)
    }

    /// The pairs, in the order of the expected declarations.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&BodyEntityLoc, &BodyEntityLoc)> {
        self.actuals.iter()
    }

    /// Whether the project pairs no declaration at all.
    pub fn is_empty(&self) -> bool {
        self.actuals.is_empty()
    }
}
