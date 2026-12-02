//! The inference engine of one body check: variables, unification, levels, and generalization.
//!
//! Nothing here survives the check: a variable is either bound by unification, generalized into
//! a [`InferTy::Param`] of the entity, or turned into the error type when a stored type is built
//! ([ADR-0017]). Generalization is the level-based algorithm of Rémy, as the note [okmij]
//! explains: a variable carries the level of the `let` that created it, unification lowers the
//! level of a variable that meets an older one, and what is still owned by a `let` when the
//! `let` ends is generalized.
//!
//! [ADR-0017]: ../../docs/adr/0017-resolved-types.md
//! [okmij]: https://okmij.org/ftp/ML/generalization.html

use mlkc_hir_def::{AdtRef, BoundVar, Kind, TypeVarId, TypeVarOwner};
use mlkc_hir_ty::Ty;

/// The id of an inference variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct VarId(u32);

/// A type as the check sees it: a resolved type, or a variable it does not know yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InferTy {
    /// The type of a mistake, which absorbs what it meets.
    Error,
    /// A data type, applied to its arguments.
    Adt {
        /// The data type ([ADR-0035]).
        ///
        /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        adt: AdtRef,
        /// The arguments.
        args: Vec<InferTy>,
    },
    /// A function.
    Fn {
        /// The parameters.
        params: Vec<InferTy>,
        /// The result.
        ret: Box<InferTy>,
    },
    /// A parameter of the entity being checked: a variable that never unifies with anything less
    /// general than itself.
    Param(TypeVarId),
    /// A binder of a type lambda the check carries structurally.
    ///
    /// A type lambda is structural only when a `?` stands under it: the check may not carry an
    /// inference variable inside a [`Ty`], so the lambda it writes is read apart, and its
    /// binder is the [`BoundVar`] the body names ([ADR-0034] §3.6).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Bound(BoundVar),
    /// A type lambda the check carries structurally, because a `?` stands under it.
    Lam {
        /// The kind of the binder.
        kind: Kind,
        /// The body, which names the binder as [`BoundVar(0)`](BoundVar).
        body: Box<InferTy>,
    },
    /// A parameter applied to type arguments.
    App {
        /// The parameter being applied.
        fun: Box<InferTy>,
        /// The arguments, in the order they are applied.
        args: Vec<InferTy>,
    },
    /// A type the check carries but does not decompose: the arrow, or a constructor spine
    /// ([ADR-0034]).
    ///
    /// A value type of kind `Type` is never one; an argument of a parameter of an arrow kind
    /// is, and so is what a variable of such a kind is solved to. The type is ground: the
    /// constructors of the type language that reach a body are closed over the binders they
    /// write, and the check only applies and compares them. A type lambda the check has to
    /// look inside is [`InferTy::Lam`].
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Opaque(Box<Ty>),
    /// A variable the check does not know yet.
    Var(VarId),
}

impl InferTy {
    /// An application, with a data type's own argument list kept flat and a ground argument
    /// list applied to a constructor the check carries.
    pub(crate) fn app(fun: Self, args: Vec<Self>) -> Self {
        if args.is_empty() {
            return fun;
        }

        match fun {
            Self::Adt { adt, args: mut own } => {
                own.extend(args);

                Self::Adt { adt, args: own }
            },
            Self::App { fun, args: mut own } => {
                own.extend(args);

                Self::app(*fun, own)
            },
            // An application of a constructor is reduced where the arguments are known: the
            // partial arrow stays an application, and a full one is a function type ([ADR-0034]).
            //
            // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
            Self::Opaque(ty) => {
                // A ground application is reduced by the type language itself
                // ([ADR-0034] §3.2).
                //
                // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
                if let Some(args) = args.iter().map(Self::ground).collect::<Option<Vec<Ty>>>() {
                    return Self::reduced(Ty::app(*ty, args));
                }

                // A type lambda applied to a type the check does not know yet is applied by
                // its binder: `?` may stand under it, so the check cannot wait for the
                // application to be ground ([ADR-0034] §3.6).
                //
                // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
                if let Ty::Lam { body, .. } = &*ty
                    && let Some((first, rest)) = args.split_first()
                {
                    let body = Self::of(body).substitute_bound(BoundVar(0), first);

                    return Self::app(body, rest.to_vec());
                }

                Self::App {
                    fun: Box::new(Self::Opaque(ty)),
                    args,
                }
            },
            // A type lambda the check carries is β-reduced by its own binder ([ADR-0034] §3.6).
            //
            // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
            Self::Lam { kind, body } => {
                let mut args = args.into_iter();
                let Some(first) = args.next() else {
                    return Self::Lam { kind, body };
                };
                let body = body.substitute_bound(BoundVar(0), &first);

                Self::app(body, args.collect())
            },
            fun => {
                Self::App {
                    fun: Box::new(fun),
                    args,
                }
            },
        }
    }

    /// The type with the binder `binder` replaced by `arg`, in the β reduction of a type lambda
    /// the check carries ([ADR-0034] §3.6).
    ///
    /// The binders outside the replaced one move one index down, and a binder inside a lambda is
    /// one index deeper on both sides, the way [`Ty::substitute`] treats its arguments.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn substitute_bound(&self, binder: BoundVar, arg: &InferTy) -> InferTy {
        match self {
            Self::Bound(var) if *var == binder => arg.clone(),
            Self::Bound(var) if var.0 > binder.0 => Self::Bound(BoundVar(var.0 - 1)),
            Self::Lam { kind, body } => {
                Self::Lam {
                    kind: kind.clone(),
                    body: Box::new(
                        body.substitute_bound(BoundVar(binder.0 + 1), &arg.shifted(1, 0)),
                    ),
                }
            },
            Self::Adt { adt, args } => {
                Self::Adt {
                    adt: adt.clone(),
                    args: args
                        .iter()
                        .map(|field| field.substitute_bound(binder, arg))
                        .collect(),
                }
            },
            Self::App { fun, args } => {
                Self::App {
                    fun: Box::new(fun.substitute_bound(binder, arg)),
                    args: args
                        .iter()
                        .map(|field| field.substitute_bound(binder, arg))
                        .collect(),
                }
            },
            Self::Fn { params, ret } => {
                Self::Fn {
                    params: params
                        .iter()
                        .map(|param| param.substitute_bound(binder, arg))
                        .collect(),
                    ret: Box::new(ret.substitute_bound(binder, arg)),
                }
            },
            Self::Error | Self::Param(_) | Self::Opaque(_) | Self::Var(_) | Self::Bound(_) => {
                self.clone()
            },
        }
    }

    /// The type with every binder free in it shifted by `amount`, counting binders above
    /// `cutoff`.
    fn shifted(&self, amount: u32, cutoff: u32) -> InferTy {
        match self {
            Self::Bound(var) if var.0 >= cutoff => Self::Bound(BoundVar(var.0 + amount)),
            Self::Lam { kind, body } => {
                Self::Lam {
                    kind: kind.clone(),
                    body: Box::new(body.shifted(amount, cutoff + 1)),
                }
            },
            Self::Adt { adt, args } => {
                Self::Adt {
                    adt: adt.clone(),
                    args: args.iter().map(|arg| arg.shifted(amount, cutoff)).collect(),
                }
            },
            Self::App { fun, args } => {
                Self::App {
                    fun: Box::new(fun.shifted(amount, cutoff)),
                    args: args.iter().map(|arg| arg.shifted(amount, cutoff)).collect(),
                }
            },
            Self::Fn { params, ret } => {
                Self::Fn {
                    params: params
                        .iter()
                        .map(|param| param.shifted(amount, cutoff))
                        .collect(),
                    ret: Box::new(ret.shifted(amount, cutoff)),
                }
            },
            Self::Error | Self::Param(_) | Self::Opaque(_) | Self::Var(_) | Self::Bound(_) => {
                self.clone()
            },
        }
    }

    /// A reduced type as the check sees it.
    ///
    /// A type that is still a constructor or an application of one stays opaque: the check
    /// compares it and applies it, and does not look inside it.
    fn reduced(ty: Ty) -> Self {
        match &ty {
            Ty::Adt { .. } | Ty::Fn { .. } | Ty::Param(_) | Ty::Error | Ty::Lam { .. } => {
                Self::of(&ty)
            },
            Ty::Arrow | Ty::Bound(_) | Ty::App { .. } | Ty::Project { .. } | Ty::Dict { .. } => {
                Self::Opaque(Box::new(ty))
            },
        }
    }

    /// The resolved type this is, if it holds no variable and no mistake.
    fn ground(&self) -> Option<Ty> {
        match self {
            Self::Error | Self::Var(_) => None,
            Self::Adt { adt, args } => {
                Some(Ty::Adt {
                    adt: adt.clone(),
                    args: args.iter().map(Self::ground).collect::<Option<Vec<Ty>>>()?,
                })
            },
            Self::Fn { params, ret } => {
                Some(Ty::Fn {
                    params: params
                        .iter()
                        .map(Self::ground)
                        .collect::<Option<Vec<Ty>>>()?,
                    ret: Box::new(ret.ground()?),
                })
            },
            Self::Param(var) => Some(Ty::Param(var.clone())),
            Self::Bound(var) => Some(Ty::Bound(*var)),
            Self::Lam { kind, body } => Some(Ty::lam(kind.clone(), body.ground()?)),
            Self::Opaque(ty) => Some((**ty).clone()),
            Self::App { fun, args } => {
                Some(Ty::app(
                    fun.ground()?,
                    args.iter().map(Self::ground).collect::<Option<Vec<Ty>>>()?,
                ))
            },
        }
    }

    /// A resolved type, as the check sees it.
    pub(crate) fn of(ty: &Ty) -> Self {
        match ty {
            Ty::Error => Self::Error,
            Ty::Adt { adt, args } => {
                Self::Adt {
                    adt: adt.clone(),
                    args: args.iter().map(Self::of).collect(),
                }
            },
            Ty::Fn { params, ret } => {
                Self::Fn {
                    params: params.iter().map(Self::of).collect(),
                    ret: Box::new(Self::of(ret)),
                }
            },
            Ty::Param(var) => Self::Param(var.clone()),
            Ty::Bound(var) => Self::Bound(*var),
            // An application of a parameter is what the check reasons about: the parameter is
            // a prefix of the arguments, and unification splits them ([`Engine::unify_application`]).
            // An application of any other constructor is a constructor the check carries whole.
            Ty::App { fun, args } if matches!(**fun, Ty::Param(_)) => {
                Self::App {
                    fun: Box::new(Self::of(fun)),
                    args: args.iter().map(Self::of).collect(),
                }
            },
            // A type lambda is structural only when a `?` stands under it: a lambda whose body
            // is ground stays a constructor the check carries whole ([ADR-0034]).
            //
            // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
            Ty::Lam { kind, body, .. } if holds_hole(body) => {
                Self::Lam {
                    kind: kind.clone(),
                    body: Box::new(Self::of(body)),
                }
            },
            Ty::Arrow | Ty::Lam { .. } | Ty::App { .. } | Ty::Project { .. } | Ty::Dict { .. } => {
                Self::Opaque(Box::new(ty.clone()))
            },
        }
    }

    /// Whether the type is the type of a mistake.
    pub(crate) fn is_error(&self) -> bool {
        matches!(self, Self::Error)
    }
}

/// What unification failed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UnifyError {
    /// Two types that have to be one are two.
    Mismatch {
        /// The type a place expects.
        expected: Box<InferTy>,
        /// The type of what is written there.
        found: Box<InferTy>,
    },
    /// A variable would contain itself.
    Recursive,
}

/// A generalized type: what a `let` binds, and what a call of a polymorphic entity uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scheme {
    /// The type, with a [`InferTy::Param`] in place of every generalized variable.
    pub(crate) ty: InferTy,
    /// The parameters the type was generalized over, in the order they were named.
    pub(crate) params: Vec<TypeVarId>,
}

/// One inference variable.
#[derive(Debug, Clone)]
struct Var {
    /// The level of the `let` that created it.
    level: u32,
    /// What it stands for, once unification bound it.
    binding: Option<InferTy>,
}

/// An equation `fun[applied] = adt[adt_args]` whose split is not decided ([ADR-0037] §7.3).
///
/// A variable applied to fewer arguments than the data type takes may become the constructor
/// applied to a prefix of the arguments, or a type lambda over any other choice of positions.
/// The equation is left for the end of the body, where the rest of the check has fixed as much
/// of it as it is going to ([`crate::check::Checker::resolve_splits`]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
#[derive(Debug, Clone)]
pub(crate) struct FlexibleSplit {
    /// The variable the application is of.
    pub(crate) fun: VarId,
    /// The arguments the variable is applied to.
    pub(crate) applied: Vec<InferTy>,
    /// The data type on the other side.
    pub(crate) adt: AdtRef,
    /// The arguments of the data type.
    pub(crate) adt_args: Vec<InferTy>,
}

/// The engine of one body check.
///
/// The types of the entity being checked are its parameters: [`Engine::owner`] names them.
#[derive(Debug, Clone)]
pub(crate) struct Engine {
    /// The variables, by id.
    vars: Vec<Var>,
    /// The level of the innermost `let` whose right side is being inferred.
    level: u32,
    /// What owns the parameters the check generalizes.
    owner: TypeVarOwner,
    /// How many parameters have been named so far.
    next_param: u32,
    /// The equations whose split is still to be chosen, in the order they were met.
    splits: Vec<FlexibleSplit>,
}

impl Engine {
    /// An engine that checks the body of `owner`.
    pub(crate) fn new(owner: TypeVarOwner) -> Self {
        Self {
            vars: Vec::new(),
            level: 0,
            owner,
            next_param: 0,
            splits: Vec::new(),
        }
    }

    /// The equations whose split the check has still to choose, in the order they were met.
    pub(crate) fn take_splits(&mut self) -> Vec<FlexibleSplit> {
        std::mem::take(&mut self.splits)
    }

    /// Whether `var` is still an unbound variable.
    pub(crate) fn is_var(&self, var: VarId) -> bool {
        matches!(self.repr(&InferTy::Var(var)), InferTy::Var(_))
    }

    /// What `var` stands for, with the links of bound variables followed.
    pub(crate) fn repr_of(&self, var: VarId) -> InferTy {
        self.repr(&InferTy::Var(var))
    }

    /// Whether `ty` holds `var`, at any depth.
    pub(crate) fn mentions_var(&self, ty: &InferTy, var: VarId) -> bool {
        match self.repr(ty) {
            InferTy::Var(found) => found == var,
            InferTy::Adt { args, .. } => args.iter().any(|arg| self.mentions_var(arg, var)),
            InferTy::App { fun, args } => {
                self.mentions_var(&fun, var) || args.iter().any(|arg| self.mentions_var(arg, var))
            },
            InferTy::Fn { params, ret } => {
                params.iter().any(|param| self.mentions_var(param, var))
                    || self.mentions_var(&ret, var)
            },
            InferTy::Lam { body, .. } => self.mentions_var(&body, var),
            InferTy::Error | InferTy::Param(_) | InferTy::Bound(_) | InferTy::Opaque(_) => false,
        }
    }

    /// A fresh variable, owned by the innermost `let`.
    pub(crate) fn fresh_var(&mut self) -> InferTy {
        self.vars.push(Var {
            level: self.level,
            binding: None,
        });

        InferTy::Var(VarId(self.vars.len() as u32 - 1))
    }

    /// Enters the region of a `let` whose right side is about to be inferred.
    pub(crate) fn enter(&mut self) {
        self.level += 1;
    }

    /// Leaves the region of a `let`, which is what makes the variables of it generalizable.
    pub(crate) fn leave(&mut self) {
        self.level -= 1;
    }

    /// Unifies what a place expects with what is written there.
    pub(crate) fn unify(&mut self, expected: &InferTy, found: &InferTy) -> Result<(), UnifyError> {
        let expected = self.reduce(self.repr(expected));
        let found = self.reduce(self.repr(found));

        match (expected, found) {
            // A mistake reports once and does not cascade.
            (InferTy::Error, _) | (_, InferTy::Error) => Ok(()),
            (InferTy::Var(left), InferTy::Var(right)) if left == right => Ok(()),
            (InferTy::Var(var), ty) => self.bind(var, &ty),
            (ty, InferTy::Var(var)) => self.bind(var, &ty),
            (InferTy::Param(left), InferTy::Param(right)) if left == right => Ok(()),
            (InferTy::Bound(left), InferTy::Bound(right)) if left == right => Ok(()),
            (InferTy::Opaque(left), InferTy::Opaque(right)) if left == right => Ok(()),
            (
                InferTy::Lam {
                    kind: left_kind,
                    body: left_body,
                },
                InferTy::Lam {
                    kind: right_kind,
                    body: right_body,
                },
            ) if left_kind == right_kind => self.unify(&left_body, &right_body),
            (
                InferTy::App {
                    fun: left,
                    args: left_args,
                },
                InferTy::App {
                    fun: right,
                    args: right_args,
                },
            ) if left_args.len() == right_args.len() => {
                self.unify(&left, &right)?;

                for (left, right) in left_args.iter().zip(&right_args) {
                    self.unify(left, right)?;
                }

                Ok(())
            },
            (
                InferTy::App {
                    fun: left,
                    args: left_args,
                },
                InferTy::Adt {
                    adt: right,
                    args: right_args,
                },
            ) => self.unify_application(&left, &left_args, &right, &right_args),
            (
                InferTy::Adt {
                    adt: left,
                    args: left_args,
                },
                InferTy::App {
                    fun: right,
                    args: right_args,
                },
            ) => self.unify_application(&right, &right_args, &left, &left_args),
            (
                InferTy::Adt {
                    adt: left,
                    args: left_args,
                },
                InferTy::Adt {
                    adt: right,
                    args: right_args,
                },
            ) if left == right && left_args.len() == right_args.len() => {
                for (left, right) in left_args.iter().zip(&right_args) {
                    self.unify(left, right)?;
                }

                Ok(())
            },
            (
                InferTy::Fn {
                    params: left,
                    ret: left_ret,
                },
                InferTy::Fn {
                    params: right,
                    ret: right_ret,
                },
            ) if left.len() == right.len() => {
                for (left, right) in left.iter().zip(&right) {
                    self.unify(left, right)?;
                }

                self.unify(&left_ret, &right_ret)
            },
            (expected, found) => {
                Err(UnifyError::Mismatch {
                    expected: Box::new(expected),
                    found: Box::new(found),
                })
            },
        }
    }

    /// Unifies an application of a variable with a data type applied to its own arguments.
    ///
    /// A constructor argument may be higher-kinded: the field of `Wrap[f : Type -> Type]` has
    /// type `f[Int]`, and constructing a `Wrap[Box]` meets the application of a variable with
    /// `Box[Int]`. The variable is the prefix of the data type's application then, and the
    /// arguments the data type was applied to are the arguments of the application ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn unify_application(
        &mut self,
        fun: &InferTy,
        args: &[InferTy],
        adt: &AdtRef,
        adt_args: &[InferTy],
    ) -> Result<(), UnifyError> {
        let mismatch = || {
            UnifyError::Mismatch {
                expected: Box::new(InferTy::App {
                    fun: Box::new(fun.clone()),
                    args: args.to_vec(),
                }),
                found: Box::new(InferTy::Adt {
                    adt: adt.clone(),
                    args: adt_args.to_vec(),
                }),
            }
        };

        match self.repr(fun) {
            InferTy::Var(var) => {
                if adt_args.len() < args.len() {
                    return Err(mismatch());
                }

                // The variable applied to fewer arguments than the data type takes has more
                // than one split: the constructor of a prefix, or a type lambda over another
                // choice of positions. What the rest of the body knows and the impl tables
                // decide it at the end ([ADR-0037] §7.3).
                //
                // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
                if adt_args.len() > args.len() {
                    self.splits.push(FlexibleSplit {
                        fun: var,
                        applied: args.to_vec(),
                        adt: adt.clone(),
                        adt_args: adt_args.to_vec(),
                    });

                    return Ok(());
                }

                for (left, right) in args.iter().zip(adt_args) {
                    self.unify(left, right)?;
                }

                self.bind(var, &InferTy::Adt {
                    adt: adt.clone(),
                    args: Vec::new(),
                })
            },
            InferTy::Adt {
                adt: fun_adt,
                args: mut own,
            } => {
                own.extend(args.iter().cloned());

                self.unify(
                    &InferTy::Adt {
                        adt: fun_adt,
                        args: own,
                    },
                    &InferTy::Adt {
                        adt: adt.clone(),
                        args: adt_args.to_vec(),
                    },
                )
            },
            _ => Err(mismatch()),
        }
    }

    /// What a type is after the applications whose arguments are known are reduced.
    ///
    /// An application of a variable is what unification reasons about, and it stays as it is;
    /// an application of a constructor the check carries is reduced with [`Ty::app`], which is
    /// what turns `(->)[Int, Bool]` into a function type and leaves `(->)[Int]` partial
    /// ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    fn reduce(&self, ty: InferTy) -> InferTy {
        match self.repr(&ty) {
            InferTy::App { fun, args } => {
                InferTy::app(
                    self.reduce(*fun),
                    args.into_iter().map(|arg| self.reduce(arg)).collect(),
                )
            },
            ty => ty,
        }
    }

    /// Binds a variable to a type, if the type can hold it.
    fn bind(&mut self, var: VarId, ty: &InferTy) -> Result<(), UnifyError> {
        let ty = self.repr(ty);

        // Two variables: the younger one is bound to the older one. The older one is what
        // another occurrence of either will find, so this is what lowers a level.
        if let InferTy::Var(other) = ty {
            if other == var {
                return Ok(());
            }

            let level = self.vars[var.0 as usize].level;
            let other_level = self.vars[other.0 as usize].level;

            return if other_level <= level {
                self.vars[var.0 as usize].binding = Some(InferTy::Var(other));
                Ok(())
            } else {
                self.vars[other.0 as usize].binding = Some(InferTy::Var(var));
                Ok(())
            };
        }

        let level = self.vars[var.0 as usize].level;
        self.occurs(var, &ty, level)?;
        self.vars[var.0 as usize].binding = Some(ty);

        Ok(())
    }

    /// Checks that `ty` does not contain `var`, lowering the level of the variables it does
    /// contain to `level`.
    fn occurs(&mut self, var: VarId, ty: &InferTy, level: u32) -> Result<(), UnifyError> {
        match ty {
            InferTy::Error | InferTy::Param(_) | InferTy::Bound(_) | InferTy::Opaque(_) => Ok(()),
            InferTy::Var(other) if *other == var => Err(UnifyError::Recursive),
            InferTy::Var(other) => {
                if let Some(binding) = self.vars[other.0 as usize].binding.clone() {
                    return self.occurs(var, &binding, level);
                }

                let slot = &mut self.vars[other.0 as usize];
                if slot.level > level {
                    slot.level = level;
                }

                Ok(())
            },
            InferTy::Adt { args, .. } => {
                for arg in args {
                    self.occurs(var, arg, level)?;
                }

                Ok(())
            },
            InferTy::App { fun, args } => {
                self.occurs(var, fun, level)?;

                for arg in args {
                    self.occurs(var, arg, level)?;
                }

                Ok(())
            },
            InferTy::Fn { params, ret } => {
                for param in params {
                    self.occurs(var, param, level)?;
                }

                self.occurs(var, ret, level)
            },
            InferTy::Lam { body, .. } => self.occurs(var, body, level),
        }
    }

    /// Generalizes a type: every variable still owned by the innermost ended `let` becomes a
    /// parameter of the entity being checked.
    pub(crate) fn generalize(&mut self, ty: &InferTy) -> Scheme {
        let mut params = Vec::new();
        let ty = self.quantify(ty, &mut params);

        Scheme { ty, params }
    }

    /// What [`Engine::generalize`] walks with.
    fn quantify(&mut self, ty: &InferTy, params: &mut Vec<TypeVarId>) -> InferTy {
        match self.repr(ty) {
            InferTy::Var(var) => {
                if self.vars[var.0 as usize].level > self.level {
                    let param = TypeVarId {
                        owner: self.owner.clone(),
                        index: self.next_param,
                    };
                    self.next_param += 1;
                    params.push(param.clone());

                    // The variable is the parameter from here on. Binding it is what makes the
                    // occurrences a stored type still holds --- the type of the lambda a `let`
                    // generalized, above all --- read as that parameter, and what keeps a second
                    // occurrence of the variable from being named a second time.
                    self.vars[var.0 as usize].binding = Some(InferTy::Param(param.clone()));

                    InferTy::Param(param)
                } else {
                    // The variable belongs to a `let` that is still being inferred, or to the
                    // signature of the entity: it is not this `let`'s to quantify.
                    InferTy::Var(var)
                }
            },
            InferTy::Adt { adt, args } => {
                InferTy::Adt {
                    adt,
                    args: args.iter().map(|arg| self.quantify(arg, params)).collect(),
                }
            },
            InferTy::App { fun, args } => {
                InferTy::app(
                    self.quantify(&fun, params),
                    args.iter().map(|arg| self.quantify(arg, params)).collect(),
                )
            },
            InferTy::Fn { params: ps, ret } => {
                InferTy::Fn {
                    params: ps
                        .iter()
                        .map(|param| self.quantify(param, params))
                        .collect(),
                    ret: Box::new(self.quantify(&ret, params)),
                }
            },
            InferTy::Lam { kind, body } => {
                InferTy::Lam {
                    kind,
                    body: Box::new(self.quantify(&body, params)),
                }
            },
            ty => ty,
        }
    }

    /// Replaces the listed parameters with fresh variables: one variable per parameter, and the
    /// same variable wherever the parameter occurs in the scheme.
    pub(crate) fn instantiate(&mut self, ty: &InferTy, params: &[TypeVarId]) -> InferTy {
        let fresh: Vec<InferTy> = params.iter().map(|_| self.fresh_var()).collect();

        self.substitute(ty, params, &fresh)
    }

    /// Replaces the listed parameters with the types a use applies them to.
    ///
    /// A parameter without an argument is the error type: a use of a data type whose arguments
    /// do not line up with its parameters is broken input, and it must not make the check panic.
    pub(crate) fn substitute_params(
        &self,
        ty: &InferTy,
        params: &[TypeVarId],
        with: &[InferTy],
    ) -> InferTy {
        self.substitute(ty, params, with)
    }

    /// What [`Engine::instantiate`] walks with: the fresh variable of every parameter, in the
    /// order of the parameters.
    fn substitute(&self, ty: &InferTy, params: &[TypeVarId], fresh: &[InferTy]) -> InferTy {
        match self.repr(ty) {
            InferTy::Param(var) => {
                match params.iter().position(|param| *param == var) {
                    Some(index) => fresh.get(index).cloned().unwrap_or(InferTy::Error),
                    None => InferTy::Param(var),
                }
            },
            InferTy::Adt { adt, args } => {
                InferTy::Adt {
                    adt,
                    args: args
                        .iter()
                        .map(|arg| self.substitute(arg, params, fresh))
                        .collect(),
                }
            },
            InferTy::App { fun, args } => {
                InferTy::app(
                    self.substitute(&fun, params, fresh),
                    args.iter()
                        .map(|arg| self.substitute(arg, params, fresh))
                        .collect(),
                )
            },
            InferTy::Fn { params: ps, ret } => {
                InferTy::Fn {
                    params: ps
                        .iter()
                        .map(|param| self.substitute(param, params, fresh))
                        .collect(),
                    ret: Box::new(self.substitute(&ret, params, fresh)),
                }
            },
            InferTy::Lam { kind, body } => {
                InferTy::Lam {
                    kind,
                    body: Box::new(self.substitute(&body, params, fresh)),
                }
            },
            ty => ty,
        }
    }

    /// Replaces every parameter of `owner` with a fresh variable: what a use of an entity does
    /// with the signature it read.
    pub(crate) fn instantiate_owned(
        &mut self,
        ty: &InferTy,
        owner: &mlkc_hir_def::TypeVarOwner,
    ) -> InferTy {
        self.instantiate_owned_with(ty, owner, &[]).0
    }

    /// The signature a use instantiated, with the parameters it replaced and the variables it
    /// replaced them with: what a constraint of the entity is instantiated with as well.
    pub(crate) fn instantiate_owned_with(
        &mut self,
        ty: &InferTy,
        owner: &mlkc_hir_def::TypeVarOwner,
        constraints: &[mlkc_hir_ty::ClassApplication],
    ) -> (InferTy, Vec<TypeVarId>, Vec<InferTy>) {
        let mut params = Vec::new();
        self.params_of(ty, owner, &mut params);

        // A parameter a function uses only in its constraints is still a parameter of the call:
        // the dictionary the caller supplies fixes it ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        for constraint in constraints {
            for arg in constraint.args() {
                self.params_of(&InferTy::of(arg), owner, &mut params);
            }
        }

        let fresh: Vec<InferTy> = params.iter().map(|_| self.fresh_var()).collect();
        let ty = self.substitute(ty, &params, &fresh);

        (ty, params, fresh)
    }

    /// Collects the parameters of `owner` a type holds.
    fn params_of(
        &self,
        ty: &InferTy,
        owner: &mlkc_hir_def::TypeVarOwner,
        params: &mut Vec<TypeVarId>,
    ) {
        match self.repr(ty) {
            InferTy::Param(var) => {
                if &var.owner == owner && !params.contains(&var) {
                    params.push(var);
                }
            },
            InferTy::Adt { args, .. } => {
                for arg in &args {
                    self.params_of(arg, owner, params);
                }
            },
            InferTy::App { fun, args } => {
                self.params_of(&fun, owner, params);

                for arg in &args {
                    self.params_of(arg, owner, params);
                }
            },
            InferTy::Fn { params: ps, ret } => {
                for param in &ps {
                    self.params_of(param, owner, params);
                }
                self.params_of(&ret, owner, params);
            },
            InferTy::Lam { body, .. } => self.params_of(&body, owner, params),
            _ => {},
        }
    }

    /// Whether the type still holds a variable the check has not resolved.
    pub(crate) fn has_var(&self, ty: &InferTy) -> bool {
        match self.repr(ty) {
            InferTy::Var(_) => true,
            InferTy::Error | InferTy::Param(_) | InferTy::Bound(_) | InferTy::Opaque(_) => false,
            InferTy::Adt { args, .. } => args.iter().any(|arg| self.has_var(arg)),
            InferTy::App { fun, args } => {
                self.has_var(&fun) || args.iter().any(|arg| self.has_var(arg))
            },
            InferTy::Fn { params, ret } => {
                params.iter().any(|param| self.has_var(param)) || self.has_var(&ret)
            },
            InferTy::Lam { body, .. } => self.has_var(&body),
        }
    }

    /// The type with every hole a `?` left read as a fresh variable ([ADR-0034] §3.6).
    ///
    /// A hole is the error type a written `?` resolved to; a mistake of the resolution is one
    /// too, and the variable it becomes only keeps an error from cascading.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub(crate) fn fill_holes(&mut self, ty: &InferTy) -> InferTy {
        match ty {
            InferTy::Error => self.fresh_var(),
            InferTy::Adt { adt, args } => {
                InferTy::Adt {
                    adt: adt.clone(),
                    args: args.iter().map(|arg| self.fill_holes(arg)).collect(),
                }
            },
            InferTy::App { fun, args } => {
                InferTy::App {
                    fun: Box::new(self.fill_holes(fun)),
                    args: args.iter().map(|arg| self.fill_holes(arg)).collect(),
                }
            },
            InferTy::Fn { params, ret } => {
                InferTy::Fn {
                    params: params.iter().map(|param| self.fill_holes(param)).collect(),
                    ret: Box::new(self.fill_holes(ret)),
                }
            },
            InferTy::Lam { kind, body } => {
                InferTy::Lam {
                    kind: kind.clone(),
                    body: Box::new(self.fill_holes(body)),
                }
            },
            other => other.clone(),
        }
    }

    /// The type to store: what the variables stand for, and the error type for one that was
    /// never resolved.
    pub(crate) fn zonk(&self, ty: &InferTy) -> Ty {
        match self.repr(ty) {
            InferTy::Error | InferTy::Var(_) => Ty::Error,
            InferTy::Adt { adt, args } => {
                Ty::Adt {
                    adt,
                    args: args.iter().map(|arg| self.zonk(arg)).collect(),
                }
            },
            InferTy::App { fun, args } => {
                Ty::app(
                    self.zonk(&fun),
                    args.iter().map(|arg| self.zonk(arg)).collect(),
                )
            },
            InferTy::Fn { params, ret } => {
                Ty::Fn {
                    params: params.iter().map(|param| self.zonk(param)).collect(),
                    ret: Box::new(self.zonk(&ret)),
                }
            },
            InferTy::Param(var) => Ty::Param(var),
            InferTy::Bound(var) => Ty::Bound(var),
            InferTy::Lam { kind, body } => Ty::lam(kind, self.zonk(&body)),
            InferTy::Opaque(ty) => *ty,
        }
    }

    /// What a variable stands for, with the links of bound variables followed.
    pub(crate) fn repr(&self, ty: &InferTy) -> InferTy {
        let mut ty = ty.clone();

        while let InferTy::Var(var) = ty {
            match self.vars[var.0 as usize].binding.clone() {
                Some(binding) => ty = binding,
                None => break,
            }
        }

        ty
    }
}

/// Whether a type written in a body holds a hole a `?` left ([ADR-0034] §3.6).
///
/// A type lambda that holds one is read apart, because the check may not carry an inference
/// variable inside a [`Ty`] ([`InferTy::Lam`]).
///
/// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
fn holds_hole(ty: &Ty) -> bool {
    match ty {
        Ty::Error => true,
        Ty::Adt { args, .. }
        | Ty::App { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. } => args.iter().any(holds_hole),
        Ty::Fn { params, ret } => params.iter().any(holds_hole) || holds_hole(ret),
        Ty::Lam { body, .. } => holds_hole(body),
        Ty::Param(_) | Ty::Bound(_) | Ty::Arrow => false,
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, AdtLoc, Attributes, EntityData, EntityLoc, FunctionData, ItemLoc, ItemSyntaxLoc,
        ItemTreeBuilder, ModuleId, Name, PathRoot, PlainPath, PlainPathId, Signature, TypeVarOwner,
        Visibility,
    };
    use mlkc_hir_ty::Ty;
    use mlkc_vfs::FileId;

    use super::{Engine, InferTy, UnifyError};

    /// A module with a function `f`, which a check generalizes over, and a data type `Int`.
    fn entities() -> (EntityLoc, EntityLoc<AdtLoc>) {
        let mut builder = ItemTreeBuilder::new(
            ModuleId(FileId::from_raw(0)),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
        );
        builder.declare(
            Some(Name::new("f")),
            EntityData::Function(FunctionData {
                attributes: Attributes::default(),
                visibility: Visibility::Private,
                signature: Signature::default(),
                ..FunctionData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("Int")),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();
        let mut owner = None;
        let mut int = None;

        for (item, _) in tree.entities() {
            match &item {
                ItemLoc::Function(_) if owner.is_none() => {
                    owner = Some(EntityLoc {
                        module: tree.module(),
                        item: item.clone(),
                    });
                },
                ItemLoc::Adt(_) => {
                    int = Some(EntityLoc {
                        module: tree.module(),
                        item: AdtLoc::try_from(item.clone()).expect("a data type"),
                    });
                },
                _ => {},
            }
        }

        (owner.expect("a function"), int.expect("a data type"))
    }

    fn function(params: Vec<InferTy>) -> InferTy {
        InferTy::Fn {
            params,
            ret: Box::new(InferTy::Error),
        }
    }

    #[test]
    fn a_partial_arrow_is_applied_by_the_check() {
        let (owner, int) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));
        let int_ty = InferTy::Adt {
            adt: int.clone().into(),
            args: Vec::new(),
        };
        let reader = InferTy::of(&Ty::app(Ty::Arrow, vec![Ty::adt(int.clone())]));

        // A parameter solved to the reader, applied to its argument, is the function type:
        // the check applies the constructor it carries instead of failing to see into it.
        let var = engine.fresh_var();
        assert_eq!(engine.unify(&var, &reader), Ok(()));

        let applied = InferTy::App {
            fun: Box::new(var),
            args: vec![int_ty.clone()],
        };
        let function = InferTy::Fn {
            params: vec![int_ty.clone()],
            ret: Box::new(int_ty.clone()),
        };

        assert_eq!(engine.unify(&applied, &function), Ok(()));
        assert_eq!(
            engine.zonk(&applied),
            Ty::function(vec![Ty::adt(int.clone())], Ty::adt(int)),
        );
    }

    #[test]
    fn a_type_lambda_with_a_hole_is_applied_apart() {
        let (owner, int) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));
        let int_ty = Ty::adt(int.clone());
        // `fn[t] => (t) -> ?`: the hole makes the lambda something the check may not carry
        // whole, so it applies it by its binder and the hole becomes a variable ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        let lambda = Ty::Lam {
            binder: mlkc_hir_def::BoundVar(0),
            kind: mlkc_hir_def::Kind::Type,
            body: Box::new(Ty::Fn {
                params: vec![Ty::Bound(mlkc_hir_def::BoundVar(0))],
                ret: Box::new(Ty::Error),
            }),
        };
        let carried = engine.fill_holes(&InferTy::of(&lambda));
        let applied = InferTy::app(carried, vec![InferTy::of(&int_ty)]);
        let expected = Ty::function(vec![int_ty.clone()], int_ty.clone());

        assert_eq!(engine.unify(&applied, &InferTy::of(&expected)), Ok(()));
        assert_eq!(engine.zonk(&applied), expected);
    }

    #[test]
    fn a_variable_unifies_with_a_type_and_is_read_back() {
        let (owner, int) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));
        let var = engine.fresh_var();
        let int_ty = InferTy::Adt {
            adt: int.clone().into(),
            args: Vec::new(),
        };

        assert_eq!(engine.unify(&var, &int_ty), Ok(()));
        // Both directions find what the variable stands for.
        assert_eq!(engine.unify(&int_ty, &var), Ok(()));
        assert_eq!(engine.zonk(&var), Ty::adt(int));
    }

    #[test]
    fn two_functions_of_different_shapes_do_not_unify() {
        let (owner, _) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));
        let var = engine.fresh_var();

        assert_eq!(engine.unify(&var, &function(vec![InferTy::Error])), Ok(()));
        assert!(matches!(
            engine.unify(&var, &function(vec![InferTy::Error, InferTy::Error])),
            Err(UnifyError::Mismatch { .. })
        ));
    }

    #[test]
    fn a_variable_does_not_contain_itself() {
        let (owner, _) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));
        let var = engine.fresh_var();
        let function = InferTy::Fn {
            params: vec![var.clone()],
            ret: Box::new(InferTy::Error),
        };

        assert_eq!(engine.unify(&var, &function), Err(UnifyError::Recursive));
    }

    #[test]
    fn what_a_let_created_is_generalized_and_instantiated_fresh() {
        let (owner, _) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));

        engine.enter();
        let var = engine.fresh_var();
        engine.leave();

        let scheme = engine.generalize(&var);
        assert_eq!(scheme.params.len(), 1);
        assert_eq!(scheme.ty, InferTy::Param(scheme.params[0].clone()));

        let first = engine.instantiate(&scheme.ty, &scheme.params);
        let second = engine.instantiate(&scheme.ty, &scheme.params);
        assert!(matches!(&first, InferTy::Var(_)));
        assert_ne!(first, second);
    }

    #[test]
    fn a_parameter_is_one_fresh_variable_wherever_it_occurs() {
        let (owner, _) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));

        engine.enter();
        let var = engine.fresh_var();
        engine.leave();

        // The scheme of `fn(x) => x`: the parameter is read in the parameters and in the
        // result, and is one variable of the entity either way.
        let scheme = engine.generalize(&InferTy::Fn {
            params: vec![var.clone()],
            ret: Box::new(var),
        });
        assert_eq!(scheme.params.len(), 1);
        assert_eq!(scheme.ty, InferTy::Fn {
            params: vec![InferTy::Param(scheme.params[0].clone())],
            ret: Box::new(InferTy::Param(scheme.params[0].clone())),
        },);

        let InferTy::Fn { params, ret } = engine.instantiate(&scheme.ty, &scheme.params) else {
            panic!("a function");
        };

        assert!(matches!(params[0], InferTy::Var(_)));
        assert_eq!(params[0], *ret);
    }

    #[test]
    fn what_an_outer_let_created_is_not_generalized_by_an_inner_one() {
        let (owner, _) = entities();
        let mut engine = Engine::new(TypeVarOwner::Entity(owner));

        let outer = engine.fresh_var();

        engine.enter();
        let inner = engine.fresh_var();
        engine.leave();

        let scheme = engine.generalize(&InferTy::Fn {
            params: vec![outer.clone(), inner],
            ret: Box::new(InferTy::Error),
        });

        assert_eq!(scheme.params.len(), 1);

        let InferTy::Fn { params, .. } = &scheme.ty else {
            panic!("a function");
        };
        assert_eq!(params[0], outer);
        assert!(matches!(params[1], InferTy::Param(_)));
    }
}
