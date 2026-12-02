//! A reading of the values of this crate, for a person and for a diff.
//!
//! The dump of a value is a text a snapshot test compares ([ADR-0006]). It is a function of the
//! value alone: no store, no item tree, no file. A data type reads as the name it was declared
//! under, and a reader that needs to know which module it came from reads the ids, not the text.
//!
//! [ADR-0006]: ../../docs/adr/0006-snapshot-testing.md

use std::fmt::Write as _;

use mlkc_hir_def::{AdtRef, AliasLoc, EntityLoc, ItemLocLike};

use crate::{
    alias_types::AliasType, checked::CheckedBody, data_types::DataTypes, module_types::ModuleTypes,
    ty::Ty,
};

/// The surface of a module, as text, one entity per line: `fun double: (Int) -> Int`.
pub fn module_types(types: &ModuleTypes) -> String {
    let mut out = String::from("MODULE TYPES");

    for (entity, ty) in types.iter() {
        let _ = write!(out, "\n  {} ", entity.item.kind().keyword());

        match entity.item.name() {
            Some(name) => {
                let _ = write!(out, "{name}");
            },
            None => {
                let _ = write!(out, "{:?}", entity.item);
            },
        }

        let _ = write!(out, ": {ty}");
    }

    for (_, data) in types.datas() {
        let _ = write!(out, "\n  data {}", data_text(data));
    }

    for (alias, shape) in types.aliases() {
        let _ = write!(out, "\n  type {}", alias_text(alias, shape));
    }

    for (class, shape) in types.classes() {
        let name = class
            .item
            .name()
            .map_or_else(|| format!("{:?}", class.item), ToString::to_string);
        let _ = write!(out, "\n  class {name}");

        for kind in shape.parameter_kinds() {
            let _ = write!(out, "\n    parameter: {kind}");
        }

        for superclass in shape.superclasses() {
            let _ = write!(out, "\n    superclass: {superclass}");
        }

        for assoc in shape.associates() {
            let _ = write!(out, "\n    assoc {:?}", assoc.assoc().item.name);

            if let Some(body) = assoc.body() {
                let _ = write!(out, " = {body}");
            }
        }

        for method in shape.methods() {
            let _ = write!(
                out,
                "\n    member {:?}: {}",
                method.member().name,
                method.ty()
            );

            if method.has_default() {
                let _ = write!(out, " [default]");
            }
        }

        if let Some(required) = shape.required() {
            let _ = write!(out, "\n    required: {required}");
        }
    }

    for (implementation, shape) in types.impls() {
        let name = implementation
            .item
            .name()
            .map_or_else(|| format!("{:?}", implementation.item), ToString::to_string);
        let _ = write!(out, "\n  impl {name}");

        if shape.is_explicit() {
            let _ = write!(out, " [explicit]");
        }

        if let Some(head) = shape.head() {
            let _ = write!(out, ": {head}");
        }

        for constraint in shape.constraints() {
            let _ = write!(out, "\n    context: {constraint}");
        }

        for equation in shape.equations() {
            let _ = write!(
                out,
                "\n    equation {:?} = {}",
                equation.assoc().item.name,
                equation.ty(),
            );
        }
    }

    out.push('\n');
    out
}

/// An alias as a reader of a dump reads it: its name, its parameters, and the type it stands for.
fn alias_text(alias: &EntityLoc<AliasLoc>, shape: &AliasType) -> String {
    let mut out = String::new();

    match alias.item.name() {
        Some(name) => out.push_str(name.as_str()),
        None => {
            let _ = write!(out, "{:?}", alias.item);
        },
    }

    if !shape.parameters().is_empty() {
        out.push('[');

        for (index, parameter) in shape.parameters().iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }

            let _ = write!(out, "{parameter}: {}", shape.parameter_kinds()[index]);
        }

        out.push(']');
    }

    let _ = write!(out, ": {}", shape.body());
    out
}

/// A data type as a reader of a dump reads it: its name, its header, and its constructors.
fn data_text(data: &DataTypes) -> String {
    let mut out = String::new();

    match data.adt() {
        AdtRef::Module(adt) => {
            match adt.item.name() {
                Some(name) => out.push_str(name.as_str()),
                None => {
                    let _ = write!(out, "{:?}", adt.item);
                },
            }
        },
        // A local data type is dumped by the id the body names it by: the body is the only
        // place its name is written, and a shape of one does not carry it.
        AdtRef::Local(id) => {
            let _ = write!(out, "{id:?}");
        },
    }

    if !data.header().is_empty() {
        out.push('(');

        for (index, field) in data.header().iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }

            let _ = write!(out, "{}: {}", field_text(field), field.ty);
        }

        out.push(')');
    }

    if data.constructors().is_empty() {
        return out;
    }

    out.push_str(" =");

    for (index, constructor) in data.constructors().iter().enumerate() {
        if index > 0 {
            out.push_str(" |");
        }

        let _ = write!(out, " {}", constructor.name);

        let fields: Vec<String> = data.constructors()[index]
            .fields
            .iter()
            .map(|field| format!("{}: {}", field_text(field), field.ty))
            .collect();

        if !fields.is_empty() {
            let _ = write!(out, "({})", fields.join(", "));
        }
    }

    out
}

/// A field of a data type: its label, or a placeholder where it is positional.
fn field_text(field: &crate::data_types::FieldType) -> String {
    field
        .label
        .as_ref()
        .map_or_else(|| "_".to_owned(), ToString::to_string)
}

/// The types of one checked body, as text, in the order of the positions of the body.
///
/// A position is the label the HIR gives a node of the body: the same node reads under the same
/// number in the dump of the body and in the dump of the types of its nodes.
pub fn checked_body(body: &CheckedBody) -> String {
    let mut out = String::from("CHECKED BODY");

    let mut exprs: Vec<_> = body.expr_types().collect();
    exprs.sort_by_key(|(id, _)| *id);

    for (id, ty) in exprs {
        // An id counts from one, and the label a person reads a node by counts from zero, as the
        // HIR dump counts.
        let _ = write!(out, "\n  expr #{}: {ty}", id.index());
    }

    let mut pats: Vec<_> = body.pat_types().collect();
    pats.sort_by_key(|(id, _)| *id);

    for (id, ty) in pats {
        let _ = write!(out, "\n  pat #{}: {ty}", id.index());
    }

    let mut locals: Vec<_> = body.local_types().collect();
    locals.sort_by_key(|(id, _)| *id);

    for (id, ty) in locals {
        let _ = write!(out, "\n  local {id:?}: {ty}");
    }

    out.push('\n');
    out
}

/// One type, as text.
pub fn ty(ty: &Ty) -> String {
    ty.to_string()
}

#[cfg(test)]
mod tests {
    use mlkc_hir_def::{BodyBuilder, Expr, Literal, LocalScope, Pat};

    use super::{CheckedBody, Ty, checked_body};

    #[test]
    fn a_checked_body_reads_in_the_order_of_the_positions_of_the_body() {
        let mut builder = BodyBuilder::new();
        let first = builder.alloc_expr(Expr::Missing);
        let second = builder.alloc_expr(Expr::Literal(Literal::Int(1)));
        let pat = builder.alloc_pat(Pat::Wildcard);
        builder.set_root(second);
        let _ = builder.finish(&LocalScope::default());

        let mut checked = CheckedBody::new();
        // Recorded out of order: the dump is what puts them in the order of the body.
        checked.set_expr_type(second, Ty::Error);
        checked.set_expr_type(first, Ty::Error);
        checked.set_pat_type(pat, Ty::Error);

        assert_eq!(
            checked_body(&checked),
            "CHECKED BODY\n  expr #0: {error}\n  expr #1: {error}\n  pat #0: {error}\n",
        );
        assert_eq!(checked.expr_type(first), Some(&Ty::Error));
        assert_eq!(checked.pat_type(pat), Some(&Ty::Error));
    }
}
