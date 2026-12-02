//! The types of one checked body.

use mlkc_hir_def::{
    ClassLoc, EntityLoc, ExprId, ImplLoc, LocalDefId, MemberLoc, PatId, PatternMember, ValueMember,
};
use rustc_hash::FxHashMap;

use crate::{class_types::ClassApplication, ty::Ty};

/// Where a dictionary a call passes comes from ([ADR-0037]).
///
/// A dictionary is a value built statically: an impl is a record, or an alias of one, and its
/// context supplies the dictionaries of its own fields. An assumption is a dictionary the
/// enclosing declaration receives as a hidden parameter.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evidence {
    /// The dictionary of an impl, with the dictionaries its context needs.
    Impl {
        /// The impl the dictionary is of.
        implementation: EntityLoc<ImplLoc>,
        /// The class application the goal had: the class of the dictionary, and its arguments
        /// as the call fixed them.
        goal: ClassApplication,
        /// The dictionaries of the impl's context, in the order the context declares them.
        context: Vec<Evidence>,
        /// The dictionaries of the superclasses of the class, in declaration order.
        ///
        /// They are chosen where the impl is declared, against the impl's own context, and
        /// they come first in the dictionary ([ADR-0040]).
        ///
        /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
        superclasses: Vec<Evidence>,
    },
    /// The dictionary the enclosing declaration receives under a binder: its index in the
    /// declaration's constraints.
    Assumption(usize),
    /// A superclass dictionary projected from another dictionary ([ADR-0037]).
    ///
    /// A binder and an explicit entry offer the goal they name and the superclass projections
    /// of it, and a projection is a field of the dictionary it is projected from
    /// ([ADR-0040]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    Project {
        /// The dictionary the superclass dictionary is a field of.
        evidence: Box<Evidence>,
        /// The class of that dictionary, whose array type the field is read from.
        base: EntityLoc<ClassLoc>,
        /// The class of the projected dictionary.
        class: EntityLoc<ClassLoc>,
        /// The arguments of the class, in the order it declares them.
        args: Vec<Ty>,
        /// The place of the superclass dictionary among the fields of the dictionary.
        index: u32,
    },
    /// A dictionary the check could not build: a mistake, a goal with no impl, or one it
    /// deferred. It absorbs what it meets.
    Error,
}

impl Evidence {
    /// The evidence with every type replaced by `f` of it ([ADR-0038]).
    ///
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    pub fn map_types(&self, f: &mut impl FnMut(&Ty) -> Ty) -> Self {
        match self {
            Self::Error => Self::Error,
            Self::Assumption(index) => Self::Assumption(*index),
            Self::Impl {
                implementation,
                goal,
                context,
                superclasses,
            } => {
                Self::Impl {
                    implementation: implementation.clone(),
                    goal: goal.map_args(&mut *f),
                    context: context.iter().map(|e| e.map_types(&mut *f)).collect(),
                    superclasses: superclasses.iter().map(|e| e.map_types(&mut *f)).collect(),
                }
            },
            Self::Project {
                evidence,
                base,
                class,
                args,
                index,
            } => {
                Self::Project {
                    evidence: Box::new(evidence.map_types(&mut *f)),
                    base: base.clone(),
                    class: class.clone(),
                    args: args.iter().map(&mut *f).collect(),
                    index: *index,
                }
            },
        }
    }

    /// The evidence with the parameters read as the arguments a use fixed them to.
    pub fn substitute(&self, params: &[Ty], args: &[Ty]) -> Self {
        self.map_types(&mut |ty| ty.substitute(params, args))
    }

    /// The evidence with the assumptions of the enclosing declaration read as `assumptions`.
    ///
    /// Only the dictionaries an impl's own context holds are read under the enclosing
    /// assumptions; an impl's superclass dictionaries are read under that impl's context, so
    /// their indices keep that meaning and are left alone ([ADR-0037], [ADR-0040]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub fn inline_assumptions(&self, assumptions: &[Self]) -> Self {
        match self {
            Self::Error => Self::Error,
            Self::Assumption(index) => assumptions.get(*index).cloned().unwrap_or(Self::Error),
            Self::Impl {
                implementation,
                goal,
                context,
                superclasses,
            } => {
                Self::Impl {
                    implementation: implementation.clone(),
                    goal: goal.clone(),
                    context: context
                        .iter()
                        .map(|evidence| evidence.inline_assumptions(assumptions))
                        .collect(),
                    superclasses: superclasses.clone(),
                }
            },
            Self::Project {
                evidence,
                base,
                class,
                args,
                index,
            } => {
                Self::Project {
                    evidence: Box::new(evidence.inline_assumptions(assumptions)),
                    base: base.clone(),
                    class: class.clone(),
                    args: args.clone(),
                    index: *index,
                }
            },
        }
    }
}

/// A call of a class method written through the class, with the dictionary first in its `{}`
/// list: `Show::show{show-int}(x)` ([ADR-0037]).
///
/// The dictionary is one of the call's evidence operands, and the rest are the method's own
/// constraints, which is what the lowering reads the method through.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryMethod {
    /// The class application of the dictionary the call wrote first.
    class: ClassApplication,
    /// The method the class declares, or a direct superclass of it.
    member: MemberLoc,
    /// The superclass the method belongs to, by its place among the class's superclasses;
    /// `None` for a method of the class itself ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    superclass: Option<u32>,
    /// The place of the dictionary among the call's evidence operands.
    dictionary: usize,
}

impl DictionaryMethod {
    /// A method call written through the class.
    pub fn new(
        class: ClassApplication,
        member: MemberLoc,
        superclass: Option<u32>,
        dictionary: usize,
    ) -> Self {
        Self {
            class,
            member,
            superclass,
            dictionary,
        }
    }

    /// The class application of the dictionary the call wrote first.
    pub fn class(&self) -> &ClassApplication {
        &self.class
    }

    /// The method the class declares.
    pub fn member(&self) -> &MemberLoc {
        &self.member
    }

    /// The superclass the method belongs to, if it is not the class's own.
    pub fn superclass(&self) -> Option<u32> {
        self.superclass
    }

    /// The place of the dictionary among the call's evidence operands.
    pub fn dictionary(&self) -> usize {
        self.dictionary
    }
}

/// What checking one body left behind: the type of every node of it.
///
/// The keys are positions inside the body, which is the natural handle inside a value that is
/// rebuilt whole ([ADR-0010]). The types are the same self-contained values everywhere else:
/// a reader of a body reads an expression's type without the state that computed it.
///
/// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckedBody {
    /// The type of every expression of the body.
    expr_types: FxHashMap<ExprId, Ty>,
    /// The type of every pattern of the body.
    pat_types: FxHashMap<PatId, Ty>,
    /// The type of every entity declared inside the body.
    local_types: FxHashMap<LocalDefId, Ty>,
    /// What every path expression that names a constructor or a selector denotes.
    value_members: FxHashMap<ExprId, ValueMember>,
    /// What every pattern path that names a constructor or a type pattern denotes.
    pattern_members: FxHashMap<PatId, PatternMember>,
    /// The dictionaries every call passes, in the order its constraints are declared.
    evidence: FxHashMap<ExprId, Vec<Evidence>>,
    /// The calls written through a class, with the dictionary first in their `{}` list.
    dictionary_methods: FxHashMap<ExprId, DictionaryMethod>,
}

impl CheckedBody {
    /// A body whose nodes have no types yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records the type of an expression, replacing what it had.
    pub fn set_expr_type(&mut self, expr: ExprId, ty: Ty) -> Option<Ty> {
        self.expr_types.insert(expr, ty)
    }

    /// Records the type of a pattern, replacing what it had.
    pub fn set_pat_type(&mut self, pat: PatId, ty: Ty) -> Option<Ty> {
        self.pat_types.insert(pat, ty)
    }

    /// Records the type of an entity declared inside the body.
    pub fn set_local_type(&mut self, local: LocalDefId, ty: Ty) -> Option<Ty> {
        self.local_types.insert(local, ty)
    }

    /// Records what a path expression denotes, where it names a constructor or a selector.
    pub fn set_value_member(&mut self, expr: ExprId, member: ValueMember) -> Option<ValueMember> {
        self.value_members.insert(expr, member)
    }

    /// What a path expression denotes, where it names a constructor or a selector.
    pub fn value_member(&self, expr: ExprId) -> Option<&ValueMember> {
        self.value_members.get(&expr)
    }

    /// Records the dictionaries a call passes, in the order its constraints are declared.
    pub fn set_evidence(&mut self, expr: ExprId, evidence: Vec<Evidence>) {
        self.evidence.insert(expr, evidence);
    }

    /// The dictionaries a call passes, if the check recorded them.
    pub fn evidence(&self, expr: ExprId) -> Option<&[Evidence]> {
        self.evidence.get(&expr).map(Vec::as_slice)
    }

    /// Records a call written through a class, with the dictionary first in its `{}` list.
    pub fn set_dictionary_method(&mut self, expr: ExprId, method: DictionaryMethod) {
        self.dictionary_methods.insert(expr, method);
    }

    /// The call written through a class, if the check recorded one at the callee.
    pub fn dictionary_method(&self, expr: ExprId) -> Option<&DictionaryMethod> {
        self.dictionary_methods.get(&expr)
    }

    /// Records what a pattern path denotes, where it names a constructor or a type pattern.
    pub fn set_pattern_member(
        &mut self,
        pat: PatId,
        member: PatternMember,
    ) -> Option<PatternMember> {
        self.pattern_members.insert(pat, member)
    }

    /// What a pattern path denotes, where it names a constructor or a type pattern.
    pub fn pattern_member(&self, pat: PatId) -> Option<&PatternMember> {
        self.pattern_members.get(&pat)
    }

    /// The type of an expression, if the check recorded one.
    pub fn expr_type(&self, expr: ExprId) -> Option<&Ty> {
        self.expr_types.get(&expr)
    }

    /// The type of a pattern, if the check recorded one.
    pub fn pat_type(&self, pat: PatId) -> Option<&Ty> {
        self.pat_types.get(&pat)
    }

    /// The type of an entity declared inside the body, if the check recorded one.
    pub fn local_type(&self, local: LocalDefId) -> Option<&Ty> {
        self.local_types.get(&local)
    }

    /// The types of the expressions of the body. The order is not the order of the source:
    /// a reader that wants one sorts the ids ([`dump`](crate::dump)).
    pub fn expr_types(&self) -> impl Iterator<Item = (ExprId, &Ty)> + '_ {
        self.expr_types.iter().map(|(id, ty)| (*id, ty))
    }

    /// The types of the patterns of the body.
    pub fn pat_types(&self) -> impl Iterator<Item = (PatId, &Ty)> + '_ {
        self.pat_types.iter().map(|(id, ty)| (*id, ty))
    }

    /// The types of the entities declared inside the body.
    pub fn local_types(&self) -> impl Iterator<Item = (LocalDefId, &Ty)> + '_ {
        self.local_types.iter().map(|(id, ty)| (*id, ty))
    }
}
