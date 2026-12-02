//! The types of one checked body.

use mlkc_hir_def::{
    ClassLoc, EntityLoc, ExprId, ImplLoc, LocalAdtId, LocalDefId, LocalImplId, LocalMemberId,
    MemberLoc, PatId, PatternMember, ValueMember,
};
use rustc_hash::FxHashMap;

use crate::{class_types::ClassApplication, data_types::DataTypes, ty::Ty};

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
    /// The dictionary of an impl declared in a `local` block ([ADR-0036]).
    ///
    /// The dictionary is built once, where the impl is declared, and every use passes the same
    /// value; its context and superclass dictionaries are the fields of that value.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    LocalImpl(LocalImplId),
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
            Self::LocalImpl(implementation) => Self::LocalImpl(*implementation),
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
            Self::LocalImpl(implementation) => Self::LocalImpl(*implementation),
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

/// How a discharged goal was discharged ([ADR-0037]).
///
/// The source is where the dictionary came from, not the shape of the dictionary: an entry
/// that names an impl is an [`GoalSource::Entry`], while the same impl found by search is
/// [`GoalSource::Impl`].
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalSource {
    /// A searched impl, one declared in a `local` block included.
    Impl,
    /// A constraint binder of the enclosing declaration.
    Binder,
    /// An entry the call wrote.
    Entry,
    /// A superclass dictionary projected from another dictionary.
    Projection,
    /// The witness of an opaque value.
    ///
    /// Opaque result types are not implemented yet; the variant is what the records will carry
    /// when they are ([ADR-0037] §10.2).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    Package,
}

/// One goal a body discharged: the goal, its normal form, the source of the dictionary, and the
/// dictionary expression ([ADR-0037]).
///
/// The record is what an optimizer and a derivation printer read; rendering belongs to the
/// host. A goal the check could not discharge has no record: the diagnostic is the record of a
/// failure, and a failed goal builds no dictionary.
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalRecord {
    /// The goal as the call wrote it, over the types the body fixed.
    goal: ClassApplication,
    /// The normal form of the goal: every argument reduced where it reduces.
    normal: ClassApplication,
    /// Where the dictionary of the goal comes from.
    source: GoalSource,
    /// The dictionary expression the check built for the goal.
    evidence: Evidence,
}

impl GoalRecord {
    /// A discharged goal.
    pub fn new(
        goal: ClassApplication,
        normal: ClassApplication,
        source: GoalSource,
        evidence: Evidence,
    ) -> Self {
        Self {
            goal,
            normal,
            source,
            evidence,
        }
    }

    /// The goal as the call wrote it.
    pub fn goal(&self) -> &ClassApplication {
        &self.goal
    }

    /// The normal form of the goal.
    pub fn normal(&self) -> &ClassApplication {
        &self.normal
    }

    /// Where the dictionary of the goal comes from.
    pub fn source(&self) -> GoalSource {
        self.source
    }

    /// The dictionary expression the check built for the goal.
    pub fn evidence(&self) -> &Evidence {
        &self.evidence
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
    /// Every goal the body discharged, in the order it discharged them ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    goals: Vec<GoalRecord>,
    /// The calls written through a class, with the dictionary first in their `{}` list.
    dictionary_methods: FxHashMap<ExprId, DictionaryMethod>,
    /// The impls declared inside the body, with the dictionaries their uses pass.
    local_impls: FxHashMap<LocalImplId, CheckedLocalImpl>,
    /// The shapes of the data types declared inside the body ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    local_datas: FxHashMap<LocalAdtId, DataTypes>,
}

/// What checking one impl declared inside a body left behind ([ADR-0036], [ADR-0037]).
///
/// The head is the class application the impl is for, over its own parameters; the context
/// and superclass dictionaries are the ones the declaration discharged, and the members are
/// the implementations of the class's methods, with the type each body is compiled at.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedLocalImpl {
    /// The class application of the head, over the impl's own parameters.
    head: ClassApplication,
    /// The impl's parameters, in the order it declares them.
    parameters: Vec<Ty>,
    /// The dictionaries of the impl's context, in declaration order.
    context: Vec<Evidence>,
    /// The dictionaries of the class's superclasses, in declaration order.
    superclasses: Vec<Evidence>,
    /// The equations the impl writes for its class's associated types.
    equations: Vec<crate::impl_types::AssocEquation>,
    /// The type of every member the impl provides, by its id.
    members: FxHashMap<LocalMemberId, CheckedLocalMember>,
}

/// A method an impl declared in a body provides ([ADR-0038]).
///
/// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedLocalMember {
    /// The type the class declares for the method, with the head's arguments substituted.
    ty: Ty,
    /// The constraints the method binds, in the order it declares them.
    constraints: Vec<ClassApplication>,
}

impl CheckedLocalMember {
    /// Records a method an impl declared in a body provides.
    pub fn new(ty: Ty, constraints: Vec<ClassApplication>) -> Self {
        Self { ty, constraints }
    }

    /// The type the class declares for the method, with the head's arguments substituted.
    pub fn ty(&self) -> &Ty {
        &self.ty
    }

    /// The constraints the method binds, in the order it declares them.
    pub fn constraints(&self) -> &[ClassApplication] {
        &self.constraints
    }
}

impl CheckedLocalImpl {
    /// Records an impl declared inside a body.
    pub fn new(
        head: ClassApplication,
        parameters: Vec<Ty>,
        context: Vec<Evidence>,
        superclasses: Vec<Evidence>,
        equations: Vec<crate::impl_types::AssocEquation>,
        members: FxHashMap<LocalMemberId, CheckedLocalMember>,
    ) -> Self {
        Self {
            head,
            parameters,
            context,
            superclasses,
            equations,
            members,
        }
    }

    /// The equations the impl writes for its class's associated types.
    pub fn equations(&self) -> &[crate::impl_types::AssocEquation] {
        &self.equations
    }

    /// The class application of the head, over the impl's own parameters.
    pub fn head(&self) -> &ClassApplication {
        &self.head
    }

    /// The impl's parameters, in the order it declares them.
    pub fn parameters(&self) -> &[Ty] {
        &self.parameters
    }

    /// The dictionaries of the impl's context, in declaration order.
    pub fn context(&self) -> &[Evidence] {
        &self.context
    }

    /// The dictionaries of the class's superclasses, in declaration order.
    pub fn superclasses(&self) -> &[Evidence] {
        &self.superclasses
    }

    /// The type of a member the impl provides, if it provides one under `id`.
    pub fn member(&self, id: LocalMemberId) -> Option<&CheckedLocalMember> {
        self.members.get(&id)
    }

    /// The members the impl provides, with what each is compiled at.
    pub fn members(&self) -> impl Iterator<Item = (LocalMemberId, &CheckedLocalMember)> + '_ {
        self.members.iter().map(|(id, member)| (*id, member))
    }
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

    /// The calls written through a class, with the dictionary first in their `{}` list.
    pub fn set_local_impl(&mut self, implementation: LocalImplId, checked: CheckedLocalImpl) {
        self.local_impls.insert(implementation, checked);
    }

    /// What checking an impl declared inside the body left behind, if the check reached it.
    pub fn local_impl(&self, implementation: LocalImplId) -> Option<&CheckedLocalImpl> {
        self.local_impls.get(&implementation)
    }

    /// The impls declared inside the body, in the order the map holds them.
    pub fn local_impls(&self) -> impl Iterator<Item = (LocalImplId, &CheckedLocalImpl)> + '_ {
        self.local_impls.iter().map(|(id, checked)| (*id, checked))
    }

    /// Records the shape of a data type declared inside the body.
    pub fn set_local_data(&mut self, id: LocalAdtId, shape: DataTypes) {
        self.local_datas.insert(id, shape);
    }

    /// The shape of a data type declared inside the body, if the check reached it.
    pub fn local_data(&self, id: LocalAdtId) -> Option<&DataTypes> {
        self.local_datas.get(&id)
    }

    /// The shapes of the data types declared inside the body.
    pub fn local_datas(&self) -> impl Iterator<Item = (LocalAdtId, &DataTypes)> + '_ {
        self.local_datas.iter().map(|(id, shape)| (*id, shape))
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

    /// Records the goals the body discharged, in the order it discharged them ([ADR-0037]).
    ///
    /// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    pub fn set_goals(&mut self, goals: Vec<GoalRecord>) {
        self.goals = goals;
    }

    /// Every goal the body discharged, in the order it discharged them.
    pub fn goals(&self) -> &[GoalRecord] {
        &self.goals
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
