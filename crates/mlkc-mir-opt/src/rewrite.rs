//! Rewrites shared by the optimization passes: how a pass reads and maps the operands of an
//! instruction, and how a pass rebuilds an arena the values of which it kept ([ADR-0042]).
//!
//! A pass of this crate is a function `Body -> Body` ([ADR-0009]): it reads a body, and it
//! produces the body it would be with one property improved. The helpers here keep the
//! rewriting of operands, terminators, and arenas written once, so that a pass says what it
//! changes and not how to walk a `match`.
//!
//! [adr-0009]: ../../docs/adr/0009-pass-contract.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_la_arena::Arena;
use mlkc_mir::{
    Block, BlockId, BlockTarget, Body, Callee, Operand, Rvalue, Stmt, StmtKind, Terminator,
    ValueData, ValueId,
};

/// Maps the operands of a callee.
pub(crate) fn map_callee_operands(callee: &mut Callee, f: &mut impl FnMut(&mut Operand)) {
    match callee {
        Callee::Direct(_) => {},
        Callee::Indirect(operand) => f(operand),
        Callee::Dictionary { dictionary, .. } => f(dictionary),
    }
}

/// Maps every operand of an rvalue.
pub(crate) fn map_rvalue_operands(rvalue: &mut Rvalue, f: &mut impl FnMut(&mut Operand)) {
    match rvalue {
        Rvalue::Use(operand) => f(operand),
        Rvalue::Const(_) | Rvalue::Capture { .. } => {},
        Rvalue::Call { callee, args } => {
            map_callee_operands(callee, f);

            for arg in args {
                f(arg);
            }
        },
        Rvalue::Closure { captures, .. } => {
            for capture in captures {
                f(capture);
            }
        },
        Rvalue::Prim { args, .. } => {
            for arg in args {
                f(arg);
            }
        },
        Rvalue::Data { fields, .. } => {
            for field in fields {
                f(field);
            }
        },
        Rvalue::Field { value, .. } => f(value),
        Rvalue::Dictionary { fields, .. } => {
            for field in fields {
                f(field);
            }
        },
        Rvalue::DictionaryField { dictionary, .. } => f(dictionary),
        Rvalue::Function { .. } => {},
        Rvalue::IsConstructor { value, .. } => f(value),
    }
}

/// Maps the operands of a terminator.
pub(crate) fn map_terminator_operands(term: &mut Terminator, f: &mut impl FnMut(&mut Operand)) {
    match term {
        Terminator::Goto { target, .. } => map_target_operands(target, f),
        Terminator::Branch {
            cond, then_, else_, ..
        } => {
            f(cond);
            map_target_operands(then_, f);
            map_target_operands(else_, f);
        },
        Terminator::Switch {
            scrutinee,
            arms,
            otherwise,
            ..
        } => {
            f(scrutinee);

            for (_, target) in arms {
                map_target_operands(target, f);
            }

            map_target_operands(otherwise, f);
        },
        Terminator::Return { value, .. } => f(value),
        Terminator::Unreachable { .. } => {},
    }
}

/// Maps the arguments of an edge.
pub(crate) fn map_target_operands(target: &mut BlockTarget, f: &mut impl FnMut(&mut Operand)) {
    for arg in &mut target.args {
        f(arg);
    }
}

/// Maps the blocks a terminator goes to, and the arguments it passes.
pub(crate) fn map_terminator_targets(
    term: &mut Terminator,
    block: &mut impl FnMut(BlockId) -> BlockId,
) {
    match term {
        Terminator::Goto { target, .. } => target.block = block(target.block),
        Terminator::Branch { then_, else_, .. } => {
            then_.block = block(then_.block);
            else_.block = block(else_.block);
        },
        Terminator::Switch {
            arms, otherwise, ..
        } => {
            for (_, target) in arms {
                target.block = block(target.block);
            }

            otherwise.block = block(otherwise.block);
        },
        Terminator::Return { .. } | Terminator::Unreachable { .. } => {},
    }
}

/// Calls `f` with every operand a value reads.
pub(crate) fn visit_rvalue_operands(rvalue: &Rvalue, f: &mut impl FnMut(&Operand)) {
    match rvalue {
        Rvalue::Use(operand) => f(operand),
        Rvalue::Const(_) | Rvalue::Capture { .. } => {},
        Rvalue::Call { callee, args } => {
            match callee {
                Callee::Direct(_) => {},
                Callee::Indirect(operand) => f(operand),
                Callee::Dictionary { dictionary, .. } => f(dictionary),
            }

            for arg in args {
                f(arg);
            }
        },
        Rvalue::Closure { captures, .. } => {
            for capture in captures {
                f(capture);
            }
        },
        Rvalue::Prim { args, .. } => {
            for arg in args {
                f(arg);
            }
        },
        Rvalue::Data { fields, .. } => {
            for field in fields {
                f(field);
            }
        },
        Rvalue::Field { value, .. } => f(value),
        Rvalue::Dictionary { fields, .. } => {
            for field in fields {
                f(field);
            }
        },
        Rvalue::DictionaryField { dictionary, .. } => f(dictionary),
        Rvalue::Function { .. } => {},
        Rvalue::IsConstructor { value, .. } => f(value),
    }
}

/// Calls `f` with every operand a terminator reads.
pub(crate) fn visit_terminator_operands(term: &Terminator, f: &mut impl FnMut(&Operand)) {
    match term {
        Terminator::Goto { target, .. } => visit_target_operands(target, f),
        Terminator::Branch {
            cond, then_, else_, ..
        } => {
            f(cond);
            visit_target_operands(then_, f);
            visit_target_operands(else_, f);
        },
        Terminator::Switch {
            scrutinee,
            arms,
            otherwise,
            ..
        } => {
            f(scrutinee);

            for (_, target) in arms {
                visit_target_operands(target, f);
            }

            visit_target_operands(otherwise, f);
        },
        Terminator::Return { value, .. } => f(value),
        Terminator::Unreachable { .. } => {},
    }
}

/// Calls `f` with the arguments of an edge.
pub(crate) fn visit_target_operands(target: &BlockTarget, f: &mut impl FnMut(&Operand)) {
    for arg in &target.args {
        f(arg);
    }
}

/// Calls `f` with every block a terminator goes to.
pub(crate) fn visit_terminator_targets(term: &Terminator, f: &mut impl FnMut(BlockId)) {
    match term {
        Terminator::Goto { target, .. } => f(target.block),
        Terminator::Branch { then_, else_, .. } => {
            f(then_.block);
            f(else_.block);
        },
        Terminator::Switch {
            arms, otherwise, ..
        } => {
            for (_, target) in arms {
                f(target.block);
            }

            f(otherwise.block);
        },
        Terminator::Return { .. } | Terminator::Unreachable { .. } => {},
    }
}

/// Whether an instruction of a body names the function `function`.
pub(crate) fn mentions_function(rvalue: &Rvalue, function: &mlkc_mir::FunctionLoc) -> bool {
    match rvalue {
        Rvalue::Call {
            callee: Callee::Direct(callee),
            ..
        }
        | Rvalue::Function { function: callee } => callee == function,
        _ => false,
    }
}

/// Assembles a body from the arenas a pass built, keeping the identity of the body it optimizes.
pub(crate) fn body_from(
    body: &Body,
    entry: BlockId,
    blocks: Arena<Block>,
    values: Arena<ValueData>,
    params: Vec<ValueId>,
) -> Body {
    Body {
        function: body.function.clone(),
        name: body.name.clone(),
        ty: body.ty.clone(),
        param_names: body.param_names.clone(),
        captures: body.captures.clone(),
        params,
        entry,
        blocks,
        values,
        locals: Arena::default(),
    }
}

/// The operands a statement reads, after the mapping.
pub(crate) fn stmt_operands(stmt: &Stmt) -> Vec<Operand> {
    let StmtKind::Assign { rvalue, .. } = &stmt.kind;
    let mut operands = Vec::new();

    visit_rvalue_operands(rvalue, &mut |operand| operands.push(operand.clone()));

    operands
}
