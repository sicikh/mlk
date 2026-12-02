//! A type, resolved, and the values a check leaves behind.
//!
//! The HIR holds a type as it is written: a [`TypeRef`] is a path, an `_`, or a mistake
//! ([ADR-0010]). This crate holds a type as it *means*: a data type named by its
//! [`EntityLoc`](mlkc_hir_def::EntityLoc), a function, or a parameter of an entity.
//! Nothing here is an inference variable, a substitution, or a level: those belong to the
//! checker that produces a [`Ty`], and none of them is storable ([ADR-0017]).
//!
//! [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
//! [ADR-0017]: ../../docs/adr/0017-resolved-types.md
//! [`TypeRef`]: mlkc_hir_def::TypeRef
//!
//! # What a check reads and leaves behind
//!
//! - [`CheckDeps`] --- what a check reads of the rest of the project: the projects, the closure
//!   the walk gathered, the surfaces the check reads, and the data types of the language;
//! - [`Ty`] --- one type, a value of its own a driver can retain, compare, and serialize;
//! - [`ModuleTypes`] --- the types of a module's entities, resolved from the signatures the
//!   module writes, which is what its readers and its own bodies read;
//! - [`CheckedBody`] --- the types of the nodes of one body, which is what an IDE reads.
//!
//! # Modules
//!
//! - [`ty`] --- a type, and how it reads.
//! - [`actuals`] --- what an expected declaration is implemented by.
//! - [`builtins`] --- the data types the language itself declares.
//! - [`module_types`] --- the type surface of a module.
//! - [`canonical`] --- the normal form of every type of a project ([ADR-0038]).
//! - [`checked`] --- the types of one checked body.
//!
//! [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
//! - [`deps`] --- what a check reads of the rest of the project.
//! - [`dump`] --- a reading of the values, for a person and for a diff.

pub mod actuals;
pub mod alias_types;
pub mod builtins;
pub mod canonical;
pub mod checked;
pub mod class_types;
pub mod data_types;
pub mod deps;
pub mod dump;
pub mod impl_types;
pub mod module_types;
pub mod ty;

pub use crate::{
    actuals::Actuals,
    alias_types::AliasType,
    builtins::{BuiltinFunction, BuiltinFunctions, Builtins},
    canonical::{CanonicalTypes, canonical_types, match_arguments, match_impl_arguments},
    checked::{
        CheckedBody, CheckedLocalImpl, CheckedLocalMember, DictionaryMethod, Evidence, GoalRecord,
        GoalSource,
    },
    class_types::{
        AssocType, ClassApplication, ClassMethodType, ClassType, ConstraintEquation, RequiredType,
    },
    data_types::{ConstructorType, DataTypes, FieldType},
    deps::CheckDeps,
    impl_types::{AliasTarget, AssocEquation, ImplType},
    module_types::ModuleTypes,
    ty::{INT_MAX, INT_MIN, Ty},
};
