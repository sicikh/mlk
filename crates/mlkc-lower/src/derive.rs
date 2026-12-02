//! What a `deriving` clause generates ([ADR-0039]).
//!
//! A derived impl is an ordinary named impl whose member bodies the compiler writes:
//! the body compares the constructors and the fields of the data type, and the context binds
//! the dictionaries the fields need ([ADR-0039]).
//! The body is checked in the data's module like any other body, and the dictionary it builds
//! is the one a searched goal finds.
//!
//! The first version derives `Eq`: a field is compared by the `Eq` dictionary of its type, a
//! recursive field through the dictionary the member is called with, and a field of a data
//! parameter through a binder the generated context declares.
//!
//! [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md

use mlkc_hir_def::{
    AdtData, AdtLoc, BinaryOp, BodyBuilder, BodySourceMap, ConstraintData, ConstructorData,
    EntityLoc, Expr, ExprId, FunctionData, ImplLoc, ImplMember, ImplMemberData, ItemLocLike,
    ItemTree, Literal, LocalScope, MatchArm, Name, Pat, PatArg, PatId, PathAnchor, PathData,
    PathRoot, Signature, TypeRef, item_data::ParamData, path::PathSegmentData,
};
use mlkc_intern::Interned;

use crate::LoweredBody;

/// The name of the member a derived `Eq` provides.
const EQ: &str = "eq";

/// The name of the member a derived `Ord` provides.
const COMPARE: &str = "compare";

/// The name of the member a derived `Show` provides.
const SHOW: &str = "show";

/// The function the standard library implements that puts one string before another; a derived
/// `Show` builds its text with it ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
const STRING_APPEND: &str = "string-append";

/// The data type an `Ord` comparison gives back.
const ORDERING: &str = "Ordering";

/// One data declaration and the class a clause derives for it.
pub(crate) struct Derived<'a> {
    /// The name the data type is declared under.
    pub name: &'a Name,
    /// The declaration of the data type.
    pub data: &'a AdtData,
    /// The class the clause names.
    pub class: &'a TypeRef,
    /// The binders the clause writes: they serve the field types they name ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    pub explicit: &'a [ConstraintData],
}

impl Derived<'_> {
    /// The class the clause derives, by its last name: `Eq`, `Ord`, or `Show`.
    pub(crate) fn class_name(&self) -> Option<Name> {
        match self.class {
            TypeRef::Path(path) => Some(path.name()),
            _ => None,
        }
    }

    /// The member an impl must provide for the derived class, if the compiler derives it.
    ///
    /// `None` for a class the first version does not derive, whose derive is reported where the
    /// clause is read ([`Derived::is_supported`]).
    pub(crate) fn member(&self) -> Option<ImplMemberData> {
        match self.class_name()?.as_str() {
            "Eq" => Some(self.member_of(EQ, "Bool")),
            "Ord" => Some(self.member_of(COMPARE, ORDERING)),
            "Show" => Some(self.show_member()),
            _ => None,
        }
    }

    /// Whether the first version derives the class the clause names.
    pub(crate) fn is_supported(&self) -> bool {
        matches!(
            self.class_name().as_ref().map(Name::as_str),
            Some("Eq" | "Ord" | "Show")
        )
    }

    /// The name of the member the generated body is, if the class is one the compiler derives.
    pub(crate) fn member_name(&self) -> Option<Name> {
        match self.class_name()?.as_str() {
            "Eq" => Some(Name::new(EQ)),
            "Ord" => Some(Name::new(COMPARE)),
            "Show" => Some(Name::new(SHOW)),
            _ => None,
        }
    }

    /// The constraints the generated bodies need, in the order the check numbers them.
    ///
    /// A data parameter that occurs in a field's type gets a binder, in the order the
    /// parameters are declared; every other field type that a field names gets one too, in the
    /// order the fields first name it ([ADR-0039]).
    /// A recursive field needs no binder: the generated body reads the member through the
    /// dictionary it is called with.
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    pub(crate) fn context(&self) -> Vec<ConstraintData> {
        let Some(prefix) = self.prefix() else {
            return Vec::new();
        };
        let mut binders = Vec::new();

        for parameter in &self.data.parameters {
            let ty = TypeRef::Path(PathData::ident(
                parameter.name.clone(),
                PathAnchor::Unresolved,
            ));

            if !self
                .field_types()
                .any(|field| mentions(field, &parameter.name))
            {
                continue;
            }

            // The clause may name the dictionary of this type itself.
            if self.matching_explicit(&ty).is_some() {
                continue;
            }

            let name = Name::new(&format!("{prefix}-{}", parameter.name.as_str()));
            let ty = self.applied(&ty);

            binders.push(ConstraintData {
                name,
                ty,
                implicit: None,
            });
        }

        let mut field_binders: Vec<(TypeRef, Name)> = Vec::new();

        for field in self.field_types() {
            if self.is_parameter(field) || self.is_recursive(field) {
                continue;
            }

            if field_binders.iter().any(|(seen, _)| seen == field)
                || self.matching_explicit(field).is_some()
            {
                continue;
            }

            let name = Name::new(&format!("{prefix}-field-{}", field_binders.len()));
            let ty = self.applied(field);

            field_binders.push((field.clone(), name.clone()));
            binders.push(ConstraintData {
                name,
                ty,
                implicit: None,
            });
        }

        binders
    }

    /// The body of the generated member, or `None` for a class the first version does not
    /// derive.
    ///
    /// The scope is the one of the data's module: a body the compiler writes names the module
    /// and its imports the way a written body does, and [`BodyBuilder::finish`] anchors the
    /// names against it.
    pub(crate) fn body(&self, scope: &LocalScope) -> Option<LoweredBody> {
        let mut builder = BodyBuilder::new();
        let (root, params) = self.build(&mut builder)?;

        for pat in params {
            builder.push_param(pat);
        }

        builder.set_root(root);

        Some(LoweredBody {
            body: builder.finish(scope),
            diagnostics: Vec::new(),
            source_map: BodySourceMap::default(),
        })
    }

    /// Writes the generated body into `builder`, and gives back its root and the patterns of
    /// its parameters.
    ///
    /// A local impl member is a function of the body that declares it, and the arena of that
    /// body is the one its generated code lives in: the builder is the body's, and the caller
    /// records the root against the member ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    pub(crate) fn build(&self, builder: &mut BodyBuilder) -> Option<(ExprId, Vec<PatId>)> {
        if !self.is_supported() {
            return None;
        }

        let x = builder.alloc_pat(Pat::Bind(Name::new("x")));
        let mut params = vec![x];

        let root = match self.class_name()?.as_str() {
            "Show" => self.show_of(builder, x),
            "Eq" => {
                let y = builder.alloc_pat(Pat::Bind(Name::new("y")));

                params.push(y);

                self.eq_of(builder, x, y)
            },
            "Ord" => {
                let y = builder.alloc_pat(Pat::Bind(Name::new("y")));

                params.push(y);

                self.compare_of(builder, x, y)
            },
            _ => return None,
        };

        Some((root, params))
    }

    /// The signature of the generated `show`: the data type, and the string it is shown as.
    fn show_member(&self) -> ImplMemberData {
        self.member_of_with(SHOW, "String", 1)
    }

    /// The signature of the generated member: the data type compared with itself, and the
    /// result the class declares.
    fn member_of(&self, member: &str, result: &str) -> ImplMemberData {
        self.member_of_with(member, result, 2)
    }

    /// The signature of a generated member that takes `arity` values of the data type.
    fn member_of_with(&self, member: &str, result: &str, arity: usize) -> ImplMemberData {
        let head = self.head();
        let result = TypeRef::Path(PathData::ident(Name::new(result), PathAnchor::Unresolved));

        ImplMemberData {
            name: Name::new(member),
            disambiguator: 0,
            data: ImplMember::Function(FunctionData {
                attributes: mlkc_hir_def::Attributes::default(),
                visibility: self.data.visibility,
                signature: Signature {
                    params: (0..arity)
                        .map(|_| {
                            ParamData {
                                ty: Some(head.clone()),
                            }
                        })
                        .collect(),
                    ret: Some(result),
                },
                has_body: true,
                type_parameters: Vec::new(),
                constraints: mlkc_hir_def::ConstraintListData::default(),
            }),
        }
    }

    /// The type of the data type applied to its parameters, which is what the derived impl is
    /// for.
    fn head(&self) -> TypeRef {
        let path = PathData {
            root: PathRoot::Named(self.name.clone()),
            root_args: self
                .data
                .parameters
                .iter()
                .map(|parameter| {
                    TypeRef::Path(PathData::ident(
                        parameter.name.clone(),
                        PathAnchor::Unresolved,
                    ))
                })
                .collect(),
            segments: Vec::new(),
            anchor: PathAnchor::Unresolved,
        };

        TypeRef::Path(path)
    }

    /// The class applied to one type argument: the type of a binder the context declares.
    fn applied(&self, ty: &TypeRef) -> TypeRef {
        let TypeRef::Path(mut path) = self.class.clone() else {
            return TypeRef::Missing;
        };

        match path.segments.last_mut() {
            Some(segment) => segment.args.push(ty.clone()),
            None => path.root_args.push(ty.clone()),
        }

        TypeRef::Path(path)
    }

    /// The prefix of the names of the generated binders: the class's name, lowercased.
    fn prefix(&self) -> Option<String> {
        Some(self.class_name()?.as_str().to_lowercase())
    }

    /// The types of the full fields of every constructor, in the order the data declares them.
    ///
    /// A header field belongs to every constructor and is named once; an own field belongs to
    /// the constructor that declares it, and a type two constructors share is named once.
    fn field_types(&self) -> impl Iterator<Item = &TypeRef> {
        let header = self.data.fields.iter();
        let own = self
            .data
            .constructors
            .iter()
            .flat_map(|constructor| constructor.fields.iter());

        header.chain(own).map(|field| &field.ty)
    }

    /// Whether the type is one of the parameters of the data type, and nothing else.
    fn is_parameter(&self, ty: &TypeRef) -> bool {
        match ty {
            TypeRef::Path(path) => {
                path.segments.is_empty()
                    && path.root_args.is_empty()
                    && path.root.name().is_some_and(|name| {
                        self.data
                            .parameters
                            .iter()
                            .any(|parameter| parameter.name == *name)
                    })
            },
            TypeRef::Impl { .. }
            | TypeRef::Fn { .. }
            | TypeRef::Lam { .. }
            | TypeRef::Infer
            | TypeRef::Missing => false,
        }
    }

    /// Whether the type is the data type itself: the field the generated body compares through
    /// the dictionary the member was called with ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn is_recursive(&self, ty: &TypeRef) -> bool {
        match ty {
            TypeRef::Path(path) => {
                path.segments.is_empty() && path.root.name().is_some_and(|name| *name == *self.name)
            },
            TypeRef::Impl { .. }
            | TypeRef::Fn { .. }
            | TypeRef::Lam { .. }
            | TypeRef::Infer
            | TypeRef::Missing => false,
        }
    }

    /// The binder the clause writes for exactly the type `ty`, if it writes one.
    fn matching_explicit(&self, ty: &TypeRef) -> Option<&Name> {
        let applied = self.applied(ty);

        self.explicit
            .iter()
            .find(|binder| binder.ty == applied)
            .map(|binder| &binder.name)
    }

    /// The binder that compares a field of `ty`, or `None` for a recursive field.
    fn binder_of(&self, ty: &TypeRef) -> Option<Name> {
        if self.is_recursive(ty) {
            return None;
        }

        if let Some(name) = self.matching_explicit(ty) {
            return Some(name.clone());
        }

        let prefix = self.prefix()?;

        if let TypeRef::Path(path) = ty
            && path.segments.is_empty()
            && path.root_args.is_empty()
            && let Some(name) = path.root.name()
            && *name != *self.name
        {
            return Some(Name::new(&format!("{prefix}-{}", name.as_str())));
        }

        let mut field_binders: Vec<&TypeRef> = Vec::new();

        for field in self.field_types() {
            if self.is_parameter(field) || self.is_recursive(field) {
                continue;
            }

            if !field_binders.contains(&field) {
                field_binders.push(field);
            }
        }

        field_binders
            .iter()
            .position(|seen| *seen == ty)
            .map(|index| Name::new(&format!("{prefix}-field-{index}")))
    }

    /// The expression that compares two values of the data type: a match of both, constructor by
    /// constructor, and the comparison of the fields of the constructor they share.
    fn eq_of(&self, builder: &mut BodyBuilder, x: PatId, y: PatId) -> ExprId {
        let x_expr = self.binding_expr(builder, "x", x);
        let mut arms = Vec::with_capacity(self.data.constructors.len());

        for (outer, constructor) in self.data.constructors.iter().enumerate() {
            let (pat, x_fields) = self.constructor_pattern(builder, constructor, outer, "x");
            // The scrutinee of the inner match is written once per arm: a node of the HIR has
            // one place, and the lowering gives a shared one a slot the other place does not
            // assign.
            let y_expr = self.binding_expr(builder, "y", y);
            let mut inner_arms = Vec::with_capacity(self.data.constructors.len());

            for (inner, other) in self.data.constructors.iter().enumerate() {
                let (inner_pat, y_fields) = self.constructor_pattern(builder, other, inner, "y");
                let body = if outer == inner {
                    self.compare_fields(builder, &x_fields, &y_fields, constructor)
                } else {
                    builder.alloc_expr(Expr::Literal(Literal::Bool(false)))
                };

                inner_arms.push(MatchArm {
                    pat: inner_pat,
                    body,
                });
            }

            arms.push(MatchArm {
                pat,
                body: builder.alloc_expr(Expr::Match {
                    scrutinee: y_expr,
                    arms: inner_arms,
                }),
            });
        }

        builder.alloc_expr(Expr::Match {
            scrutinee: x_expr,
            arms,
        })
    }

    /// The expression that orders two values of the data type: a match of both, constructor by
    /// constructor, and the lexicographic comparison of the fields of the constructor they
    /// share ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn compare_of(&self, builder: &mut BodyBuilder, x: PatId, y: PatId) -> ExprId {
        let x_expr = self.binding_expr(builder, "x", x);
        let mut arms = Vec::with_capacity(self.data.constructors.len());

        for (outer, constructor) in self.data.constructors.iter().enumerate() {
            let (pat, x_fields) = self.constructor_pattern(builder, constructor, outer, "x");
            let y_expr = self.binding_expr(builder, "y", y);
            let mut inner_arms = Vec::with_capacity(self.data.constructors.len());

            for (inner, other) in self.data.constructors.iter().enumerate() {
                let (inner_pat, y_fields) = self.constructor_pattern(builder, other, inner, "y");
                let body = if outer == inner {
                    self.lexicographic(builder, &x_fields, &y_fields, constructor)
                } else if outer < inner {
                    self.ordering_expr(builder, "Less")
                } else {
                    self.ordering_expr(builder, "Greater")
                };

                inner_arms.push(MatchArm {
                    pat: inner_pat,
                    body,
                });
            }

            arms.push(MatchArm {
                pat,
                body: builder.alloc_expr(Expr::Match {
                    scrutinee: y_expr,
                    arms: inner_arms,
                }),
            });
        }

        builder.alloc_expr(Expr::Match {
            scrutinee: x_expr,
            arms,
        })
    }

    /// The comparison of the full fields of two values of one constructor, joined by `&&`.
    fn compare_fields(
        &self,
        builder: &mut BodyBuilder,
        x_fields: &[ExprId],
        y_fields: &[ExprId],
        constructor: &ConstructorData,
    ) -> ExprId {
        let mut comparison: Option<ExprId> = None;

        for (index, (left, right)) in x_fields.iter().zip(y_fields).enumerate() {
            let ty = self.field_type(index, constructor);
            let call = self.member_call(builder, ty, EQ, &[*left, *right]);

            comparison = Some(match comparison {
                Some(previous) => {
                    builder.alloc_expr(Expr::Binary {
                        lhs: previous,
                        op: BinaryOp::And,
                        rhs: call,
                    })
                },
                None => call,
            });
        }

        comparison.unwrap_or_else(|| builder.alloc_expr(Expr::Literal(Literal::Bool(true))))
    }

    /// The lexicographic comparison of the full fields of one constructor.
    ///
    /// The last field's comparison gives back its own result when it is not `Equal`; every
    /// earlier field asks the same and falls through to the fields after it.
    fn lexicographic(
        &self,
        builder: &mut BodyBuilder,
        x_fields: &[ExprId],
        y_fields: &[ExprId],
        constructor: &ConstructorData,
    ) -> ExprId {
        let mut result = self.ordering_expr(builder, "Equal");

        for (index, (left, right)) in x_fields.iter().zip(y_fields).enumerate().rev() {
            let ty = self.field_type(index, constructor);
            let call = self.member_call(builder, ty, COMPARE, &[*left, *right]);

            result = self.match_ordering(builder, call, result);
        }

        result
    }

    /// The expression that shows a value of the data type: a match of it, constructor by
    /// constructor, and the text of the constructor the value was built with ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn show_of(&self, builder: &mut BodyBuilder, x: PatId) -> ExprId {
        let x_expr = self.binding_expr(builder, "x", x);
        let mut arms = Vec::with_capacity(self.data.constructors.len());

        for (index, constructor) in self.data.constructors.iter().enumerate() {
            let (pat, fields) = self.constructor_pattern(builder, constructor, index, "x");
            let body = self.show_constructor(builder, constructor, &fields);

            arms.push(MatchArm { pat, body });
        }

        builder.alloc_expr(Expr::Match {
            scrutinee: x_expr,
            arms,
        })
    }

    /// The text of one constructor: its name, and the spelling of its fields ([ADR-0039]).
    ///
    /// The text is built from the pieces with `string-append`, which the standard library
    /// implements; a field a constructor declares under a label is written `label = value`.
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn show_constructor(
        &self,
        builder: &mut BodyBuilder,
        constructor: &ConstructorData,
        fields: &[ExprId],
    ) -> ExprId {
        // A single private constructor the type exposes a type pattern for is shown under the
        // type's name, which is the one the pattern is written with ([ADR-0039]).
        //
        // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
        let name = if self.data.type_pattern && !constructor.visibility.is_public() {
            self.name.as_str()
        } else {
            constructor.name.as_str()
        };

        if fields.is_empty() {
            return self.string_literal(builder, name);
        }

        let mut text = self.string_literal(builder, &format!("{name}("));

        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                let separator = self.string_literal(builder, ", ");

                text = self.append_string(builder, text, separator);
            }

            if let Some(label) = self.field_label(index, constructor) {
                let label = self.string_literal(builder, &format!("{label} = "));

                text = self.append_string(builder, text, label);
            }

            let ty = self.field_type(index, constructor);
            let shown = self.member_call(builder, ty, SHOW, &[*field]);

            text = self.append_string(builder, text, shown);
        }

        let closing = self.string_literal(builder, ")");

        self.append_string(builder, text, closing)
    }

    /// A string literal of the standard library's text ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn string_literal(&self, builder: &mut BodyBuilder, text: &str) -> ExprId {
        builder.alloc_expr(Expr::Literal(Literal::Str(Interned::new_str(text))))
    }

    /// One text followed by another, through the function the standard library implements
    /// ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn append_string(&self, builder: &mut BodyBuilder, left: ExprId, right: ExprId) -> ExprId {
        let path = PathData {
            root: PathRoot::Named(Name::new("std")),
            root_args: Vec::new(),
            segments: vec![
                PathSegmentData {
                    name: Name::new("core"),
                    args: Vec::new(),
                },
                PathSegmentData {
                    name: Name::new(STRING_APPEND),
                    args: Vec::new(),
                },
            ],
            anchor: PathAnchor::Unresolved,
        };
        let path = builder.intern_path(path);
        let callee = builder.alloc_expr(Expr::Path(path));

        builder.alloc_expr(Expr::Call {
            callee,
            args: vec![left, right],
            dictionaries: Vec::new(),
        })
    }

    /// The label the `index`th full field of one constructor is declared under.
    fn field_label<'a>(
        &'a self,
        index: usize,
        constructor: &'a ConstructorData,
    ) -> Option<&'a Name> {
        if index < self.data.fields.len() {
            self.data.fields[index].label.as_ref()
        } else {
            constructor.fields[index - self.data.fields.len()]
                .label
                .as_ref()
        }
    }

    /// The type of the `index`th full field of one constructor.
    fn field_type<'a>(&'a self, index: usize, constructor: &'a ConstructorData) -> &'a TypeRef {
        if index < self.data.fields.len() {
            &self.data.fields[index].ty
        } else {
            &constructor.fields[index - self.data.fields.len()].ty
        }
    }

    /// A call of `member` over a field of `ty`.
    fn member_call(
        &self,
        builder: &mut BodyBuilder,
        ty: &TypeRef,
        member: &str,
        args: &[ExprId],
    ) -> ExprId {
        let callee = match self.binder_of(ty) {
            Some(binder) => {
                let path = PathData {
                    root: PathRoot::Named(binder),
                    root_args: Vec::new(),
                    segments: vec![PathSegmentData {
                        name: Name::new(member),
                        args: Vec::new(),
                    }],
                    anchor: PathAnchor::Unresolved,
                };

                builder.intern_path(path)
            },
            // A recursive field is the data type itself: the member reads itself through the
            // dictionary the impl built, which is the dictionary the body is called with.
            None => {
                let path = PathData::ident(Name::new(member), PathAnchor::Unresolved);

                builder.intern_path(path)
            },
        };

        let callee = builder.alloc_expr(Expr::Path(callee));

        builder.alloc_expr(Expr::Call {
            callee,
            args: args.to_vec(),
            dictionaries: Vec::new(),
        })
    }

    /// One constructor of `Ordering`, written where a value belongs.
    fn ordering_expr(&self, builder: &mut BodyBuilder, constructor: &str) -> ExprId {
        let path = PathData {
            root: PathRoot::Named(Name::new(ORDERING)),
            root_args: Vec::new(),
            segments: vec![PathSegmentData {
                name: Name::new(constructor),
                args: Vec::new(),
            }],
            anchor: PathAnchor::Unresolved,
        };
        let path = builder.intern_path(path);

        builder.alloc_expr(Expr::Path(path))
    }

    /// The result of one field's comparison: `Less` and `Greater` stand, and `Equal` is the
    /// comparison of the fields after it.
    fn match_ordering(
        &self,
        builder: &mut BodyBuilder,
        scrutinee: ExprId,
        equal: ExprId,
    ) -> ExprId {
        let mut arms = Vec::with_capacity(3);

        for (constructor, body) in [("Less", None), ("Greater", None), ("Equal", Some(equal))] {
            let body = body.unwrap_or_else(|| self.ordering_expr(builder, constructor));
            let pat = self.ordering_pattern(builder, constructor);

            arms.push(MatchArm { pat, body });
        }

        builder.alloc_expr(Expr::Match { scrutinee, arms })
    }

    /// The pattern of one constructor of `Ordering`.
    fn ordering_pattern(&self, builder: &mut BodyBuilder, constructor: &str) -> PatId {
        let path = PathData {
            root: PathRoot::Named(Name::new(ORDERING)),
            root_args: Vec::new(),
            segments: vec![PathSegmentData {
                name: Name::new(constructor),
                args: Vec::new(),
            }],
            anchor: PathAnchor::Unresolved,
        };
        let path = builder.intern_path(path);

        builder.alloc_pat(Pat::Path(path))
    }

    /// A pattern of one constructor that binds every full field, and the expressions that read
    /// the bindings back.
    fn constructor_pattern(
        &self,
        builder: &mut BodyBuilder,
        constructor: &ConstructorData,
        index: usize,
        prefix: &str,
    ) -> (mlkc_hir_def::PatId, Vec<ExprId>) {
        let path = PathData {
            root: PathRoot::Named(self.name.clone()),
            root_args: Vec::new(),
            segments: vec![PathSegmentData {
                name: constructor.name.clone(),
                args: Vec::new(),
            }],
            anchor: PathAnchor::Unresolved,
        };
        let path = builder.intern_path(path);
        let count = self.data.fields.len() + constructor.fields.len();
        let mut args = Vec::with_capacity(count);
        let mut exprs = Vec::with_capacity(count);

        for field in 0..count {
            let name = Name::new(&format!("{prefix}{index}-{field}"));
            let pat = builder.alloc_pat(Pat::Bind(name));

            args.push(PatArg::Positional(pat));
            exprs.push(self.binding_expr(builder, &format!("{prefix}{index}-{field}"), pat));
        }

        let pat = if args.is_empty() {
            builder.alloc_pat(Pat::Path(path))
        } else {
            builder.alloc_pat(Pat::Constructor { path, args })
        };

        (pat, exprs)
    }

    /// An expression that reads a pattern's binding.
    fn binding_expr(
        &self,
        builder: &mut BodyBuilder,
        name: &str,
        pat: mlkc_hir_def::PatId,
    ) -> ExprId {
        let path = builder.intern_path(PathData::ident(Name::new(name), PathAnchor::Binding(pat)));

        builder.alloc_expr(Expr::Path(path))
    }
}

/// The body a clause generates for the impl `implementation` over `data`, if it generates one.
///
/// The impl is the one the item tree holds: its head is the class applied to the data, and the
/// data is the declaration the body compares ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
pub fn lower_derived(
    tree: &ItemTree,
    data: &EntityLoc<AdtLoc>,
    implementation: &EntityLoc<ImplLoc>,
) -> Option<LoweredBody> {
    let name = data.item.name()?;
    let declaration = data.item.data_in(tree)?;
    let implementation_data = implementation.item.data_in(tree)?;
    let class = class_of(implementation_data.head.as_ref()?)?;
    let shape = Derived {
        name,
        data: declaration,
        class: &class,
        explicit: &implementation_data.constraints.binders,
    };

    shape.body(tree.scope())
}

/// The name of the member a clause generates for the impl `implementation` over `data`.
pub fn derived_member(
    tree: &ItemTree,
    data: &EntityLoc<AdtLoc>,
    implementation: &EntityLoc<ImplLoc>,
) -> Option<Name> {
    let name = data.item.name()?;
    let declaration = data.item.data_in(tree)?;
    let implementation_data = implementation.item.data_in(tree)?;
    let class = class_of(implementation_data.head.as_ref()?)?;
    let shape = Derived {
        name,
        data: declaration,
        class: &class,
        explicit: &implementation_data.constraints.binders,
    };

    shape.member_name()
}

/// The class a derived impl's head applies the data to: the head without its last argument.
fn class_of(head: &TypeRef) -> Option<TypeRef> {
    let TypeRef::Path(mut path) = head.clone() else {
        return None;
    };
    let popped = match path.segments.last_mut() {
        Some(segment) => segment.args.pop().is_some(),
        None => path.root_args.pop().is_some(),
    };

    popped.then_some(TypeRef::Path(path))
}

/// Whether the type mentions a name at any depth.
fn mentions(ty: &TypeRef, name: &Name) -> bool {
    match ty {
        TypeRef::Path(path) => {
            path.root.name().is_some_and(|root| *root == *name)
                || path.root_args.iter().any(|arg| mentions(arg, name))
                || path
                    .segments
                    .iter()
                    .flat_map(|segment| &segment.args)
                    .any(|arg| mentions(arg, name))
        },
        TypeRef::Impl { ty } => mentions(ty, name),
        TypeRef::Fn { params, ret } => {
            params.iter().any(|param| mentions(param, name)) || mentions(ret, name)
        },
        // A type lambda binds its own names; a name it binds is not the data parameter.
        TypeRef::Lam { parameters, body } => {
            !parameters.iter().any(|parameter| parameter.name == *name) && mentions(body, name)
        },
        TypeRef::Infer | TypeRef::Missing => false,
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{
        AdtData, ConstructorData, FieldData, Kind, Name, PathAnchor, PathData, TypeParameterData,
        TypeRef, Visibility,
    };

    use super::Derived;

    fn data() -> AdtData {
        AdtData {
            parameters: vec![TypeParameterData {
                name: Name::new("a"),
                kind: Kind::Type,
            }],
            constructors: vec![ConstructorData {
                name: Name::new("Box"),
                visibility: Visibility::Public,
                fields: Vec::new(),
                primary: true,
            }],
            ..AdtData::default()
        }
    }

    #[test]
    fn a_parameter_a_field_names_gets_a_binder() {
        let mut data = data();
        data.constructors[0].fields.push(FieldData {
            label: None,
            ty: TypeRef::Path(PathData::ident(Name::new("a"), PathAnchor::Unresolved)),
        });
        let class = TypeRef::Path(PathData::ident(Name::new("Eq"), PathAnchor::Unresolved));
        let derived = Derived {
            name: &Name::new("Box"),
            data: &data,
            class: &class,
            explicit: &[],
        };
        let context = derived.context();

        assert_eq!(context.len(), 1);
        assert_eq!(context[0].name, Name::new("eq-a"));
    }

    #[test]
    fn a_concrete_field_gets_a_binder_in_the_order_the_fields_name_it() {
        let mut data = data();
        data.constructors[0].fields.push(FieldData {
            label: None,
            ty: TypeRef::Path(PathData::ident(Name::new("Int"), PathAnchor::Unresolved)),
        });
        let class = TypeRef::Path(PathData::ident(Name::new("Eq"), PathAnchor::Unresolved));
        let derived = Derived {
            name: &Name::new("Box"),
            data: &data,
            class: &class,
            explicit: &[],
        };
        let context = derived.context();

        assert_eq!(context.len(), 1);
        assert_eq!(context[0].name, Name::new("eq-field-0"));
    }
}
