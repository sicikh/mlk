//! The kind of a type.
//!
//! Kinds are lexical and ground ([ADR-0034]): a kind is `Type` or an arrow between kinds,
//! it is written where a parameter is declared, and an omitted annotation is `Type`.
//! There is no kind inference and no kind variable.
//!
//! [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md

use std::fmt;

/// The kind of a type: `Type`, or a function from one kind to another.
///
/// An arrow associates to the right, so `Type -> Type -> Type` is
/// `Arrow(Type, Arrow(Type, Type))`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Kind {
    /// The kind of a type that has values.
    #[default]
    Type,
    /// The kind of a type that takes a `from` and gives back a `to`:
    /// `Type -> Type` is the kind of a type constructor.
    Arrow(Box<Kind>, Box<Kind>),
}

impl Kind {
    /// The kind of a type that takes a `from` and gives back a `to`.
    pub fn arrow(from: Self, to: Self) -> Self {
        Self::Arrow(Box::new(from), Box::new(to))
    }

    /// The `from` and the `to` of an arrow kind, if this is one.
    pub fn as_arrow(&self) -> Option<(&Self, &Self)> {
        match self {
            Self::Arrow(from, to) => Some((from, to)),
            Self::Type => None,
        }
    }

    /// How many arguments a type of this kind takes.
    pub fn arity(&self) -> usize {
        match self {
            Self::Type => 0,
            Self::Arrow(_, to) => 1 + to.arity(),
        }
    }
}

impl fmt::Display for Kind {
    /// The kind as it is written: `Type`, `Type -> Type`, `Type -> Type -> Type`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Type => f.write_str("Type"),
            Self::Arrow(from, to) => write!(f, "{from} -> {to}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;

    fn arrow(from: Kind, to: Kind) -> Kind {
        Kind::arrow(from, to)
    }

    #[test]
    fn a_kind_reads_as_the_arrows_it_is_made_of() {
        assert_eq!(Kind::Type.to_string(), "Type");
        assert_eq!(arrow(Kind::Type, Kind::Type).to_string(), "Type -> Type");
        assert_eq!(
            arrow(Kind::Type, arrow(Kind::Type, arrow(Kind::Type, Kind::Type)),).to_string(),
            "Type -> Type -> Type -> Type",
        );
    }

    #[test]
    fn an_arrow_kind_reports_its_parts_and_arity() {
        let higher = arrow(Kind::Type, arrow(Kind::Type, Kind::Type));

        assert_eq!(higher.arity(), 2);
        assert_eq!(Kind::Type.arity(), 0);

        let (from, to) = higher.as_arrow().expect("an arrow kind");
        assert_eq!(from, &Kind::Type);
        assert_eq!(to, &arrow(Kind::Type, Kind::Type));

        assert!(Kind::Type.as_arrow().is_none());
    }

    #[test]
    fn a_kind_that_is_not_written_is_type() {
        assert_eq!(Kind::default(), Kind::Type);
    }
}
