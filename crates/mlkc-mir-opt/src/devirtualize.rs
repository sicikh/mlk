//! `devirtualize`: a call through a dictionary the body built is a call of the function value in
//! it ([ADR-0042]).
//!
//! Every dictionary of the language is a value built statically ([ADR-0037]): the fields of a
//! `Rvalue::Dictionary` are the operands the impl wrote, so a dictionary a body holds is read
//! without the search a virtual dispatch would need. The pass follows the construction through
//! the field reads --- a superclass dictionary is a field too --- and replaces a method call
//! through a known dictionary by a call of the function value the field holds, and a field read
//! of a known dictionary by the operand the construction wrote.
//!
//! The call that results is still a call of a closure ([`mlkc_mir::Callee::Indirect`]); the
//! backend's `lir-devirtualize` turns it into a direct call of the function the closure holds.
//!
//! [adr-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
//! [adr-0042]: ../../docs/adr/0042-optimization-pipeline.md

use mlkc_hir_def::{ClassLoc, EntityLoc};
use mlkc_mir::{Body, Callee, Operand, Place, Rvalue, StmtKind};

/// What a value of the body is known to be: a dictionary of the class, with the fields the
/// construction wrote.
#[derive(Debug, Clone)]
struct Known {
    class: EntityLoc<ClassLoc>,
    fields: Vec<Operand>,
}

/// Replaces the calls and field reads of `body` whose dictionary or function value is known.
pub(crate) fn run(body: &Body) -> Body {
    let known = known_values(body);

    if known.iter().all(Option::is_none) {
        return body.clone();
    }

    let mut body = body.clone();

    for (_, block) in body.blocks.iter_mut() {
        for stmt in &mut block.stmts {
            let StmtKind::Assign { rvalue, .. } = &mut stmt.kind;

            match rvalue {
                Rvalue::DictionaryField {
                    class,
                    dictionary,
                    index,
                } => {
                    let Some(known) = known_of(dictionary, &known) else {
                        continue;
                    };

                    if &known.class != class {
                        continue;
                    }

                    let Some(field) = known.fields.get(*index as usize) else {
                        continue;
                    };

                    let field = field.clone();
                    *rvalue = Rvalue::Use(field);
                },
                Rvalue::Call { callee, .. } => {
                    *callee = devirtualized(callee, &known);
                },
                _ => {},
            }
        }
    }

    body
}

/// The callee a call runs through when its dictionary is known.
fn devirtualized(callee: &Callee, known: &[Option<Known>]) -> Callee {
    match callee {
        Callee::Dictionary {
            class,
            dictionary,
            index,
            ..
        } => {
            let Some(known) = known_of(dictionary, known) else {
                return callee.clone();
            };

            if &known.class != class {
                return callee.clone();
            }

            let Some(field) = known.fields.get(*index as usize) else {
                return callee.clone();
            };

            Callee::Indirect(field.clone())
        },
        _ => callee.clone(),
    }
}

/// The known value an operand reads, if it reads one.
fn known_of<'a>(operand: &Operand, known: &'a [Option<Known>]) -> Option<&'a Known> {
    let Operand::Value(value) = operand else {
        return None;
    };

    known.get(value.index())?.as_ref()
}

/// What every value of the body is known to be, to a fixpoint.
fn known_values(body: &Body) -> Vec<Option<Known>> {
    let mut known: Vec<Option<Known>> = vec![None; body.values.len()];

    for (_, block) in body.blocks.iter() {
        for stmt in &block.stmts {
            let StmtKind::Assign {
                place: Place::Value(value),
                rvalue,
            } = &stmt.kind
            else {
                continue;
            };

            known[value.index()] = match rvalue {
                Rvalue::Dictionary { class, fields } => {
                    Some(Known {
                        class: class.clone(),
                        fields: fields.clone(),
                    })
                },
                _ => None,
            };
        }
    }

    // A field of a known dictionary is known when the field is: the dictionary of a superclass
    // is one field of the dictionary of a class, and a function value is another.
    for _ in 0..=body.values.len() {
        let mut changed = false;

        for (_, block) in body.blocks.iter() {
            for stmt in &block.stmts {
                match &stmt.kind {
                    StmtKind::Assign {
                        place: Place::Value(value),
                        rvalue:
                            Rvalue::DictionaryField {
                                class,
                                dictionary,
                                index,
                            },
                    } => {
                        let Some(found) = known_of(dictionary, &known) else {
                            continue;
                        };

                        if &found.class != class {
                            continue;
                        }

                        let Some(field) = found.fields.get(*index as usize) else {
                            continue;
                        };
                        let Some(next) = known_of(field, &known).cloned() else {
                            continue;
                        };

                        if known[value.index()].is_none() {
                            known[value.index()] = Some(next);
                            changed = true;
                        }
                    },
                    StmtKind::Assign {
                        place: Place::Value(value),
                        rvalue: Rvalue::Use(operand),
                    } => {
                        let Some(next) = known_of(operand, &known).cloned() else {
                            continue;
                        };

                        if known[value.index()].is_none() {
                            known[value.index()] = Some(next);
                            changed = true;
                        }
                    },
                    _ => {},
                }
            }
        }

        if !changed {
            break;
        }
    }

    known
}

/// The values of a body by position, which the tests read.
#[cfg(test)]
pub(crate) fn definitions(body: &Body) -> std::collections::BTreeMap<usize, Rvalue> {
    let mut definitions = std::collections::BTreeMap::new();

    for (_, block) in body.blocks.iter() {
        for stmt in &block.stmts {
            if let StmtKind::Assign {
                place: Place::Value(value),
                rvalue,
            } = &stmt.kind
            {
                definitions.insert(value.index(), rvalue.clone());
            }
        }
    }

    definitions
}

#[cfg(test)]
mod tests {
    use mlkc_hir_ty::Ty;
    use mlkc_mir::{
        Block, BodyBuilder, Callee, Const, FunctionLoc, Operand, Place, Rvalue, Stmt, StmtKind,
        Terminator, ValueData,
    };
    use mlkc_span::Span;

    use super::run;

    #[test]
    fn a_call_through_a_known_dictionary_reads_the_function_it_holds() {
        let (owner, class) = crate::test_support::module();
        let method = FunctionLoc::Entity(owner.clone());
        let mut builder = BodyBuilder::new(FunctionLoc::Entity(owner), Ty::Error);
        let implementation = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let value = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let dictionary = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let result = builder.value(ValueData {
            span: Span::dummy(),
            ty: Ty::Error,
        });
        let entry = builder.block(Block {
            params: Vec::new(),
            stmts: vec![
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(implementation),
                        rvalue: Rvalue::Function { function: method },
                    },
                    span: Span::dummy(),
                },
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(value),
                        rvalue: Rvalue::Const(Const::Int(1)),
                    },
                    span: Span::dummy(),
                },
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(dictionary),
                        rvalue: Rvalue::Dictionary {
                            class: class.clone(),
                            fields: vec![Operand::Value(implementation)],
                        },
                    },
                    span: Span::dummy(),
                },
                Stmt {
                    kind: StmtKind::Assign {
                        place: Place::Value(result),
                        rvalue: Rvalue::Call {
                            callee: Callee::Dictionary {
                                class,
                                dictionary: Operand::Value(dictionary),
                                index: 0,
                                ty: Ty::Error,
                            },
                            args: vec![Operand::Value(dictionary), Operand::Value(value)],
                        },
                    },
                    span: Span::dummy(),
                },
            ],
            term: Terminator::Return {
                value: Operand::Value(result),
                span: Span::dummy(),
            },
        });
        let body = builder.finish(entry);
        let devirtualized = run(&body);
        let call = super::definitions(&devirtualized)
            .values()
            .find_map(|rvalue| {
                match rvalue {
                    Rvalue::Call { callee, .. } => Some(callee.clone()),
                    _ => None,
                }
            })
            .expect("the call to be there");

        assert_eq!(call, Callee::Indirect(Operand::Value(implementation)));
    }
}
