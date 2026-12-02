//! A type, resolved.

use std::fmt;

use mlkc_hir_def::{
    AdtRef, AssocLoc, BoundVar, ClassLoc, EntityLoc, ItemLocLike, Kind, MemberLoc, TypeVarId,
    TypeVarOwner,
};

/// The smallest `Int`: the payload of `i31ref` is 31 bits ([ADR-0018][adr-0018]).
///
/// [adr-0018]: ../../docs/adr/0018-values-as-words.md
pub const INT_MIN: i64 = -(1 << 30);

/// The largest `Int`: the payload of `i31ref` is 31 bits ([ADR-0018][adr-0018]).
///
/// [adr-0018]: ../../docs/adr/0018-values-as-words.md
pub const INT_MAX: i64 = (1 << 30) - 1;

/// A type, resolved: no path is left unresolved, and no inference variable survives.
///
/// A `Ty` owns everything it names, so it is a value of its own: it clones, compares, and
/// serializes without a store, and a reader in another module interprets it without retaining
/// the module that wrote it ([ADR-0010], [ADR-0017]).
///
/// [ADR-0010]: ../../docs/adr/0010-stable-entity-identity.md
/// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    /// The type of something that could not be typed: broken syntax, a name that denotes
    /// nothing, a mistake already reported.
    ///
    /// It absorbs what it meets, so one mistake is one report.
    Error,

    /// A data type, applied to its arguments: `Int`, `Map[Int, Str]`.
    Adt {
        /// The data type: one of a module, or of the body that declares it ([ADR-0035]).
        ///
        /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
        adt: AdtRef,
        /// The arguments, in the order they are applied.
        args: Vec<Ty>,
    },

    /// An associated-type projection, applied to a prefix of its arguments: the
    /// `Index::Output[List[a], Int]` of a class's namespace ([ADR-0034], [ADR-0036]).
    ///
    /// The arguments are flat: the arguments of the class come first, then the associated
    /// type's own arguments. A projection is never wrapped in [`Ty::App`], and a shorter list
    /// is a partial application ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    Project {
        /// The class the associated type belongs to.
        class: EntityLoc<ClassLoc>,
        /// The associated type itself.
        assoc: EntityLoc<AssocLoc>,
        /// The class arguments first, then the associated type's own arguments.
        args: Vec<Ty>,
    },

    /// A function: what it takes, and what it gives back.
    Fn {
        /// The parameters, in the order the function takes them.
        params: Vec<Ty>,
        /// The result.
        ret: Box<Ty>,
    },

    /// A parameter of the entity the type belongs to: the `a` of `forall a. a -> a`.
    ///
    /// It is the only variable a resolved type may hold: an inference variable is resolved or
    /// generalized before anything is stored ([ADR-0017]). A parameter of a kind with arrows may
    /// be applied, which is [`Ty::App`].
    ///
    /// [ADR-0017]: ../../docs/adr/0017-resolved-types.md
    Param(TypeVarId),

    /// A parameter applied to type arguments: the `f` of `f[Int]`.
    ///
    /// The application is flat: `fun` is never an `App`, and `args` is not empty. A data type
    /// applied to its arguments is a [`Ty::Adt`] instead, whose arguments belong to the data type
    /// ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    App {
        /// The parameter being applied.
        fun: Box<Ty>,
        /// The arguments, in the order they are applied.
        args: Vec<Ty>,
    },

    /// The builtin binary type constructor `(->)`, of kind `Type -> Type -> Type` ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Arrow,

    /// A binder of an enclosing type lambda, by its de Bruijn index ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Bound(BoundVar),

    /// A dictionary of a class at its arguments ([ADR-0040]).
    ///
    /// It is not a source type: no declaration writes one, and it reaches only the ABI of a
    /// constrained function, the hidden parameter it is passed as, and the value a call builds.
    /// A dictionary is one word, and a heap record of its fields.
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    Dict {
        /// The class the dictionary is of.
        class: EntityLoc<ClassLoc>,
        /// The arguments of the class, in the order it declares its parameters.
        args: Vec<Ty>,
    },

    /// A type-level function: its binder and the kind it stands for, and the type they abstract.
    ///
    /// A surface lambda of several binders is a nest of one-binder lambdas, so `binder` is the
    /// index the body sees ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    Lam {
        /// The binder the body refers to.
        binder: BoundVar,
        /// The kind the binder stands for.
        kind: Kind,
        /// The type the binder abstracts.
        body: Box<Ty>,
    },
}

impl Ty {
    /// The type of a data type that takes no arguments.
    pub fn adt(adt: impl Into<AdtRef>) -> Self {
        Self::Adt {
            adt: adt.into(),
            args: Vec::new(),
        }
    }

    /// The type of a function of `params` that gives back `ret`.
    pub fn function(params: Vec<Self>, ret: Self) -> Self {
        Self::Fn {
            params,
            ret: Box::new(ret),
        }
    }

    /// A parameter applied to type arguments.
    ///
    /// Applying a data type writes the arguments into its own flat list, so the result is a
    /// [`Ty::Adt`] and never an application of one; applying a lambda substitutes its binder, and
    /// the full application of the arrow is the canonical function type ([ADR-0034]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub fn app(fun: Self, args: Vec<Self>) -> Self {
        if args.is_empty() {
            return fun;
        }

        match fun {
            Self::Adt { adt, args: mut own } => {
                own.extend(args);

                Self::Adt { adt, args: own }
            },
            Self::Project {
                class,
                assoc,
                args: mut own,
            } => {
                own.extend(args);

                Self::Project {
                    class,
                    assoc,
                    args: own,
                }
            },
            Self::App { fun, args: mut own } => {
                own.extend(args);

                Self::app(*fun, own)
            },
            Self::Arrow if args.len() == 2 => {
                let mut args = args.into_iter();
                let param = args.next().unwrap_or(Self::Error);
                let ret = args.next().unwrap_or(Self::Error);

                Self::Fn {
                    params: vec![param],
                    ret: Box::new(ret),
                }
            },
            Self::Lam {
                binder,
                kind: _,
                body,
            } => {
                let mut args = args.into_iter();
                let arg = args.next().unwrap_or(Self::Error);
                let body = substitute_bound(&body, binder, &arg);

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

    /// The type with `params` replaced by `args` ([ADR-0034]).
    ///
    /// The parameters are the variables of an alias ([ADR-0041]); an argument that is itself a
    /// binder is shifted for every lambda the substitution enters, so it keeps referring to the
    /// lambda that wrote it. A parameter with no argument is left where it is.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    pub fn substitute(&self, params: &[Self], args: &[Self]) -> Self {
        self.substitute_at(params, args, 0)
    }

    /// What [`Ty::substitute`] walks with: how many lambdas it entered.
    fn substitute_at(&self, params: &[Self], args: &[Self], cutoff: u32) -> Self {
        match self {
            Self::Param(_) => {
                match params.iter().position(|param| param == self) {
                    Some(index) => {
                        args.get(index)
                            .map_or_else(|| self.clone(), |arg| shift_bound(arg, cutoff, 0))
                    },
                    None => self.clone(),
                }
            },
            Self::Adt { adt, args: fields } => {
                Self::Adt {
                    adt: adt.clone(),
                    args: fields
                        .iter()
                        .map(|field| field.substitute_at(params, args, cutoff))
                        .collect(),
                }
            },
            Self::Project {
                class,
                assoc,
                args: fields,
            } => {
                Self::Project {
                    class: class.clone(),
                    assoc: assoc.clone(),
                    args: fields
                        .iter()
                        .map(|field| field.substitute_at(params, args, cutoff))
                        .collect(),
                }
            },
            Self::Dict {
                class,
                args: fields,
            } => {
                Self::Dict {
                    class: class.clone(),
                    args: fields
                        .iter()
                        .map(|field| field.substitute_at(params, args, cutoff))
                        .collect(),
                }
            },
            Self::App { fun, args: fields } => {
                Self::app(
                    fun.substitute_at(params, args, cutoff),
                    fields
                        .iter()
                        .map(|field| field.substitute_at(params, args, cutoff))
                        .collect(),
                )
            },
            Self::Fn { params: tys, ret } => {
                Self::Fn {
                    params: tys
                        .iter()
                        .map(|ty| ty.substitute_at(params, args, cutoff))
                        .collect(),
                    ret: Box::new(ret.substitute_at(params, args, cutoff)),
                }
            },
            Self::Lam { kind, body, .. } => {
                Self::lam(kind.clone(), body.substitute_at(params, args, cutoff + 1))
            },
            Self::Error | Self::Arrow | Self::Bound(_) => self.clone(),
        }
    }

    /// A type-level function of one binder ([ADR-0034]).
    ///
    /// Eta reduces a lambda whose body is a constructor spine ending in the binder: `fn[t] =>
    /// F[t]` is `F` when `t` is not free in `F` ([ADR-0034]). A lambda whose body is a one-parameter
    /// function type returning the binder is the partial arrow: `fn[t] => r -> t` is `(->)[r]`,
    /// which is what makes the body of `Reader` the arrow rather than a lambda around a function
    /// type.
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    pub fn lam(kind: Kind, body: Self) -> Self {
        let binder = BoundVar(0);

        match &body {
            Self::Adt { adt, args }
                if args.last() == Some(&Self::Bound(binder))
                    && !args[..args.len() - 1]
                        .iter()
                        .any(|arg| occurs_bound(arg, binder)) =>
            {
                Self::Adt {
                    adt: adt.clone(),
                    args: args[..args.len() - 1].to_vec(),
                }
            },
            Self::Project { class, assoc, args }
                if args.last() == Some(&Self::Bound(binder))
                    && !args[..args.len() - 1]
                        .iter()
                        .any(|arg| occurs_bound(arg, binder)) =>
            {
                Self::Project {
                    class: class.clone(),
                    assoc: assoc.clone(),
                    args: args[..args.len() - 1].to_vec(),
                }
            },
            Self::App { fun, args }
                if args.last() == Some(&Self::Bound(binder))
                    && !occurs_bound(fun, binder)
                    && !args[..args.len() - 1]
                        .iter()
                        .any(|arg| occurs_bound(arg, binder)) =>
            {
                Self::app((**fun).clone(), args[..args.len() - 1].to_vec())
            },
            Self::Fn { params, ret }
                if kind == Kind::Type
                    && params.len() == 1
                    && **ret == Self::Bound(binder)
                    && !occurs_bound(&params[0], binder) =>
            {
                Self::app(Self::Arrow, vec![params[0].clone()])
            },
            _ => {
                Self::Lam {
                    binder,
                    kind,
                    body: Box::new(body),
                }
            },
        }
    }

    /// The type with the own parameters of one member read as the parameters of another
    /// ([ADR-0036]).
    ///
    /// A class method and the impl member that provides it declare their own type parameters,
    /// and the two positions are what the types agree on: a parameter of the class's member is
    /// read as the parameter of the impl's member declared at the same position.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    pub fn rename_member_params(&self, from: &MemberLoc, to: &MemberLoc) -> Self {
        match self {
            Self::Param(var) if matches!(&var.owner, TypeVarOwner::Member(owner) if owner == from) => {
                Self::Param(TypeVarId {
                    owner: TypeVarOwner::Member(to.clone()),
                    index: var.index,
                })
            },
            Self::Adt { adt, args } => {
                Self::Adt {
                    adt: adt.clone(),
                    args: args
                        .iter()
                        .map(|arg| arg.rename_member_params(from, to))
                        .collect(),
                }
            },
            Self::Project { class, assoc, args } => {
                Self::Project {
                    class: class.clone(),
                    assoc: assoc.clone(),
                    args: args
                        .iter()
                        .map(|arg| arg.rename_member_params(from, to))
                        .collect(),
                }
            },
            Self::Dict { class, args } => {
                Self::Dict {
                    class: class.clone(),
                    args: args
                        .iter()
                        .map(|arg| arg.rename_member_params(from, to))
                        .collect(),
                }
            },
            Self::App { fun, args } => {
                Self::app(
                    fun.rename_member_params(from, to),
                    args.iter()
                        .map(|arg| arg.rename_member_params(from, to))
                        .collect(),
                )
            },
            Self::Fn { params, ret } => {
                Self::Fn {
                    params: params
                        .iter()
                        .map(|param| param.rename_member_params(from, to))
                        .collect(),
                    ret: Box::new(ret.rename_member_params(from, to)),
                }
            },
            Self::Lam { kind, body, .. } => {
                Self::lam(kind.clone(), body.rename_member_params(from, to))
            },
            Self::Error | Self::Param(_) | Self::Arrow | Self::Bound(_) => self.clone(),
        }
    }

    /// Whether the type is the type of a mistake.
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error)
    }

    /// The parameters and the result of the type, if it is a function.
    pub fn as_function(&self) -> Option<(&[Self], &Self)> {
        match self {
            Self::Fn { params, ret } => Some((params, ret)),
            _ => None,
        }
    }
}

/// Whether `binder` occurs free in `ty`.
///
/// A lambda inside shifts the index the occurrence would use, so the binder looked for is one
/// deeper under every binder.
fn occurs_bound(ty: &Ty, binder: BoundVar) -> bool {
    match ty {
        Ty::Bound(var) => *var == binder,
        Ty::Lam { body, .. } => occurs_bound(body, BoundVar(binder.0 + 1)),
        Ty::Adt { args, .. }
        | Ty::App { args, .. }
        | Ty::Project { args, .. }
        | Ty::Dict { args, .. } => args.iter().any(|arg| occurs_bound(arg, binder)),
        Ty::Fn { params: tys, ret } => {
            tys.iter().any(|ty| occurs_bound(ty, binder)) || occurs_bound(ret, binder)
        },
        Ty::Error | Ty::Param(_) | Ty::Arrow => false,
    }
}

/// Replaces the binder `binder` in `ty` with `arg`, shifting the other binders accordingly.
///
/// This is β reduction: the argument takes the place of the binder, every binder outside it
/// moves one index down, and a binder inside a lambda is one index deeper on both sides.
fn substitute_bound(ty: &Ty, binder: BoundVar, arg: &Ty) -> Ty {
    match ty {
        Ty::Bound(var) if *var == binder => arg.clone(),
        Ty::Bound(var) if var.0 > binder.0 => Ty::Bound(BoundVar(var.0 - 1)),
        Ty::Lam {
            binder: _,
            kind,
            body,
        } => {
            let arg = shift_bound(arg, 1, 0);
            let body = substitute_bound(body, BoundVar(binder.0 + 1), &arg);

            Ty::lam(kind.clone(), body)
        },
        Ty::Adt { adt, args } => {
            Ty::Adt {
                adt: adt.clone(),
                args: args
                    .iter()
                    .map(|field| substitute_bound(field, binder, arg))
                    .collect(),
            }
        },
        Ty::Project { class, assoc, args } => {
            Ty::Project {
                class: class.clone(),
                assoc: assoc.clone(),
                args: args
                    .iter()
                    .map(|field| substitute_bound(field, binder, arg))
                    .collect(),
            }
        },
        Ty::Dict { class, args } => {
            Ty::Dict {
                class: class.clone(),
                args: args
                    .iter()
                    .map(|field| substitute_bound(field, binder, arg))
                    .collect(),
            }
        },
        Ty::App { fun, args } => {
            let fun = substitute_bound(fun, binder, arg);
            let args = args
                .iter()
                .map(|field| substitute_bound(field, binder, arg))
                .collect();

            Ty::app(fun, args)
        },
        Ty::Fn { params: tys, ret } => {
            Ty::Fn {
                params: tys
                    .iter()
                    .map(|ty| substitute_bound(ty, binder, arg))
                    .collect(),
                ret: Box::new(substitute_bound(ret, binder, arg)),
            }
        },
        Ty::Error | Ty::Param(_) | Ty::Arrow | Ty::Bound(_) => ty.clone(),
    }
}

/// Shifts every binder free in `ty` by `amount`, counting binders above `cutoff`.
fn shift_bound(ty: &Ty, amount: u32, cutoff: u32) -> Ty {
    match ty {
        Ty::Bound(var) if var.0 >= cutoff => Ty::Bound(BoundVar(var.0 + amount)),
        Ty::Lam { binder, kind, body } => {
            Ty::Lam {
                binder: *binder,
                kind: kind.clone(),
                body: Box::new(shift_bound(body, amount, cutoff + 1)),
            }
        },
        Ty::Adt { adt, args } => {
            Ty::Adt {
                adt: adt.clone(),
                args: args
                    .iter()
                    .map(|arg| shift_bound(arg, amount, cutoff))
                    .collect(),
            }
        },
        Ty::Project { class, assoc, args } => {
            Ty::Project {
                class: class.clone(),
                assoc: assoc.clone(),
                args: args
                    .iter()
                    .map(|arg| shift_bound(arg, amount, cutoff))
                    .collect(),
            }
        },
        Ty::Dict { class, args } => {
            Ty::Dict {
                class: class.clone(),
                args: args
                    .iter()
                    .map(|arg| shift_bound(arg, amount, cutoff))
                    .collect(),
            }
        },
        Ty::App { fun, args } => {
            Ty::app(
                shift_bound(fun, amount, cutoff),
                args.iter()
                    .map(|arg| shift_bound(arg, amount, cutoff))
                    .collect(),
            )
        },
        Ty::Fn { params: tys, ret } => {
            Ty::Fn {
                params: tys
                    .iter()
                    .map(|ty| shift_bound(ty, amount, cutoff))
                    .collect(),
                ret: Box::new(shift_bound(ret, amount, cutoff)),
            }
        },
        Ty::Error | Ty::Param(_) | Ty::Arrow | Ty::Bound(_) => ty.clone(),
    }
}

impl fmt::Display for Ty {
    /// The type as a reader of a message reads it: `Int`, `(Int, Bool) -> Int`,
    /// `{error}` for a mistake.
    ///
    /// A data type reads as its name. The name is the one it was declared under, and not where it
    /// was declared: a message says the type, and a reader who wants to know which module it
    /// came from asks for the [`EntityLoc`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error => f.write_str("{error}"),
            Self::Adt { adt, args } => {
                match adt {
                    AdtRef::Module(adt) => {
                        let name = adt
                            .item
                            .name()
                            .map_or_else(|| format!("{:?}", adt.item), ToString::to_string);

                        f.write_str(&name)?;
                    },
                    // A local data type has no name of its own outside the body that declares
                    // it: what a message can say is the id the body names it by.
                    AdtRef::Local(id) => write!(f, "{id:?}")?,
                }

                if !args.is_empty() {
                    f.write_str("[")?;
                    for (index, arg) in args.iter().enumerate() {
                        if index > 0 {
                            f.write_str(", ")?;
                        }
                        write!(f, "{arg}")?;
                    }
                    f.write_str("]")?;
                }

                Ok(())
            },
            Self::Project { assoc, args, .. } => {
                let class = assoc.item.class.item.name().map_or_else(
                    || format!("{:?}", assoc.item.class.item),
                    ToString::to_string,
                );
                write!(f, "{class}::{name}", name = assoc.item.name)?;

                if !args.is_empty() {
                    f.write_str("[")?;
                    for (index, arg) in args.iter().enumerate() {
                        if index > 0 {
                            f.write_str(", ")?;
                        }
                        write!(f, "{arg}")?;
                    }
                    f.write_str("]")?;
                }

                Ok(())
            },
            Self::Fn { params, ret } => {
                f.write_str("(")?;
                for (index, param) in params.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{param}")?;
                }
                f.write_str(") -> ")?;

                // A result that is itself a function reads with its own parentheses, so that
                // `(Int) -> (Int) -> Int` does not read as two ways to say one thing.
                match ret.as_ref() {
                    Self::Fn { .. } => write!(f, "({ret})"),
                    ret => write!(f, "{ret}"),
                }
            },
            Self::Dict { class, args } => {
                let name = class
                    .item
                    .name()
                    .map_or_else(|| format!("{:?}", class.item), ToString::to_string);
                write!(f, "dict {name}")?;

                if !args.is_empty() {
                    f.write_str("[")?;

                    for (index, arg) in args.iter().enumerate() {
                        if index > 0 {
                            f.write_str(", ")?;
                        }

                        write!(f, "{arg}")?;
                    }

                    f.write_str("]")?;
                }

                Ok(())
            },
            Self::Param(var) => write!(f, "'{}", var.index),
            Self::Bound(var) => write!(f, "#{}", var.0),
            Self::Arrow => f.write_str("(->)"),
            Self::Lam { binder, kind, body } => {
                write!(f, "fn[#{} : {kind}] => {body}", binder.0)
            },
            Self::App { fun, args } => {
                write!(f, "{fun}[")?;

                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{arg}")?;
                }

                f.write_str("]")
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, AdtLoc, Attributes, EntityData, EntityLoc, ItemSyntaxLoc, ItemTreeBuilder,
        ModuleId, Name, PathRoot, PlainPath, PlainPathId, TypeVarId, Visibility,
    };
    use mlkc_vfs::FileId;

    use super::Ty;

    fn adt(name: &str) -> EntityLoc<AdtLoc> {
        let mut builder = ItemTreeBuilder::new(
            ModuleId(FileId::from_raw(0)),
            PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")])),
        );
        builder.declare(
            Some(Name::new(name)),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );

        let tree = builder.finish();
        let (item, _) = tree
            .entities()
            .next()
            .expect("the data type to be declared");

        EntityLoc {
            module: tree.module(),
            item: AdtLoc::try_from(item).expect("a data type"),
        }
    }

    #[test]
    fn a_type_reads_as_the_names_it_is_made_of() {
        let int = Ty::adt(adt("Int"));
        let bool_ = Ty::adt(adt("Bool"));

        assert_eq!(int.to_string(), "Int");
        assert_eq!(Ty::Error.to_string(), "{error}");
        assert_eq!(
            Ty::function(vec![int.clone(), bool_.clone()], int.clone()).to_string(),
            "(Int, Bool) -> Int",
        );
        assert_eq!(
            Ty::function(vec![], Ty::function(vec![int.clone()], bool_.clone())).to_string(),
            "() -> ((Int) -> Bool)",
        );
        assert_eq!(
            Ty::Adt {
                adt: adt("Map").into(),
                args: vec![int.clone(), bool_.clone()],
            }
            .to_string(),
            "Map[Int, Bool]",
        );
    }

    #[test]
    fn a_parameter_reads_as_a_letter_and_its_index() {
        let var = TypeVarId {
            owner: mlkc_hir_def::TypeVarOwner::Entity(EntityLoc {
                module: ModuleId(FileId::from_raw(0)),
                item: mlkc_hir_def::ItemLoc::Adt(adt("Int").item),
            }),
            index: 0,
        };

        assert_eq!(Ty::Param(var).to_string(), "'0");
    }

    #[test]
    fn a_function_reads_its_parts_back() {
        let ty = Ty::function(vec![Ty::adt(adt("Int"))], Ty::adt(adt("Bool")));
        let (params, ret) = ty.as_function().expect("a function");

        assert_eq!(params, [Ty::adt(adt("Int"))]);
        assert_eq!(ret, &Ty::adt(adt("Bool")));
        assert!(Ty::Error.as_function().is_none());
    }

    #[test]
    fn an_applied_parameter_reads_with_its_arguments() {
        let var = TypeVarId {
            owner: mlkc_hir_def::TypeVarOwner::Entity(EntityLoc {
                module: ModuleId(FileId::from_raw(0)),
                item: mlkc_hir_def::ItemLoc::Adt(adt("Map").item),
            }),
            index: 0,
        };

        let applied = Ty::app(Ty::Param(var), vec![Ty::adt(adt("Int"))]);

        assert_eq!(applied.to_string(), "'0[Int]");
    }

    #[test]
    fn applying_a_data_type_extends_its_own_arguments() {
        let map = Ty::adt(adt("Map"));
        let int = Ty::adt(adt("Int"));
        let boolean = Ty::adt(adt("Bool"));

        assert_eq!(Ty::app(map, vec![int.clone(), boolean.clone()]), Ty::Adt {
            adt: adt("Map").into(),
            args: vec![int, boolean],
        });
    }

    #[test]
    fn a_lambda_applied_to_an_argument_substitutes_its_binder() {
        use mlkc_hir_def::{BoundVar, Kind};

        let int = Ty::adt(adt("Int"));
        let boolean = Ty::adt(adt("Bool"));
        let body = Ty::Adt {
            adt: adt("Map").into(),
            args: vec![Ty::Bound(BoundVar(0)), int.clone()],
        };

        assert_eq!(
            Ty::app(Ty::lam(Kind::Type, body), vec![boolean.clone()]),
            Ty::Adt {
                adt: adt("Map").into(),
                args: vec![boolean, int],
            },
        );
    }

    #[test]
    fn a_lambda_over_a_spine_ending_in_its_binder_is_the_spine() {
        use mlkc_hir_def::{BoundVar, Kind};

        let body = Ty::Adt {
            adt: adt("List").into(),
            args: vec![Ty::Bound(BoundVar(0))],
        };

        assert_eq!(Ty::lam(Kind::Type, body), Ty::adt(adt("List")));
    }

    #[test]
    fn a_lambda_over_a_function_returning_its_binder_is_the_partial_arrow() {
        use mlkc_hir_def::{BoundVar, Kind};

        // `fn[a] => r -> a` is the reader: the arrow applied to `r`, not a lambda around
        // a function type ([ADR-0034]).
        //
        // [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
        let body = Ty::Fn {
            params: vec![Ty::adt(adt("Int"))],
            ret: Box::new(Ty::Bound(BoundVar(0))),
        };

        assert_eq!(Ty::lam(Kind::Type, body), Ty::App {
            fun: Box::new(Ty::Arrow),
            args: vec![Ty::adt(adt("Int"))],
        });
    }

    #[test]
    fn the_partial_arrow_applied_to_its_argument_is_a_function() {
        let int = Ty::adt(adt("Int"));
        let boolean = Ty::adt(adt("Bool"));
        let partial = Ty::app(Ty::Arrow, vec![int.clone()]);

        assert_eq!(partial, Ty::App {
            fun: Box::new(Ty::Arrow),
            args: vec![int.clone()],
        });
        assert_eq!(Ty::app(partial, vec![boolean.clone()]), Ty::Fn {
            params: vec![int],
            ret: Box::new(boolean),
        });
    }

    #[test]
    fn an_outer_binder_is_shifted_under_an_inner_lambda() {
        use mlkc_hir_def::{BoundVar, Kind};

        let int = Ty::adt(adt("Int"));
        let boolean = Ty::adt(adt("Bool"));
        let inner = Ty::Lam {
            binder: BoundVar(0),
            kind: Kind::Type,
            body: Box::new(Ty::Adt {
                adt: adt("Pair").into(),
                args: vec![Ty::Bound(BoundVar(1)), Ty::Bound(BoundVar(0)), int],
            }),
        };
        let outer = Ty::Lam {
            binder: BoundVar(0),
            kind: Kind::Type,
            body: Box::new(inner),
        };

        assert_eq!(Ty::app(outer, vec![boolean.clone()]), Ty::Lam {
            binder: BoundVar(0),
            kind: Kind::Type,
            body: Box::new(Ty::Adt {
                adt: adt("Pair").into(),
                args: vec![boolean, Ty::Bound(BoundVar(0)), Ty::adt(adt("Int"))],
            }),
        },);
    }
}
