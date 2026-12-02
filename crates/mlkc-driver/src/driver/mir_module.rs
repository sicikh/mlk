//! The module of one module: the functions it declares, the functions it calls, and the
//! signature of every one of them ([ADR-0021]).
//!
//! A callee the module declares is called by its index; every other callee is an import: a
//! function of another module of the program, or one declared `#[extern]`, which a host
//! implements. What an import carries is the name the linker resolves --- the canonical path of
//! the module the function belongs to, and the name of the function ([ADR-0021]).
//!
//! Every function is flat here: the body of an entity, a function declared in a `local`, and a
//! lambda are functions of the module alike ([ADR-0019][adr-0019]), each named by the entity it
//! was lifted out of and by what it is there --- `fib`, `fib::aux`, `fib::<mlkc@lambda-0>`.
//!
//! [adr-0019]: ../../docs/adr/0019-mir.md
//! [adr-0021]: ../../docs/adr/0021-translation-units.md

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use mlkc_codegen_wasm::{DataKey, FnSignature, ModuleFunction, ModuleImport, ModuleMir};
use mlkc_hir_def::{
    BodyEntityLoc, BodyLoc, EntityData, EntityLoc, FunctionLoc, ItemLoc, ItemLocLike, MemberOwner,
    ModuleId, Name,
};
use mlkc_hir_ty::{DataTypes, Ty};
use mlkc_mir::{Callee, FunctionLoc as MirFunctionLoc, Rvalue, StmtKind};

use super::{Driver, Lowered, ModuleMirSlot, Pass, Unit, entries_are_the_same};

impl Driver {
    /// The canonical name of `module`: the path of the project it belongs to, and the path of
    /// the module inside it ([ADR-0021]).
    ///
    /// `None` when the module belongs to no project the graph holds, which is a module a host
    /// pushed on its own: it has no name another module could import.
    ///
    /// [adr-0021]: ../../docs/adr/0021-translation-units.md
    pub fn module_name(&mut self, module: ModuleId) -> Option<String> {
        let project = self.projects.project_of(module)?.clone();
        let index = self.module_index(&project)?;
        let path = index
            .iter()
            .find(|(_, it)| *it == module)
            .map(|(path, _)| path.iter().map(Name::as_str).collect::<Vec<_>>().join("::"))?;

        if path.is_empty() {
            return Some(project.as_str().to_owned());
        }

        Some(format!("{}::{path}", project.as_str()))
    }

    /// The module of `module`: the functions it declares, flat, and the functions they call.
    ///
    /// `None` when the module is not one the front end read clean, or when a body of it, a
    /// signature it writes, or an import of a callee cannot be read: a module that is not whole
    /// is not a value a host assembles.
    pub fn mir_module(&mut self, module: ModuleId) -> Option<Arc<ModuleMir>> {
        let name = self.module_name(module)?;
        let inputs = self.check_inputs(module)?;
        let lowered = Arc::clone(&inputs.lowered);
        let builtins = inputs.builtins.clone();
        // The signatures cross the module boundary in their canonical form: a body is lowered
        // against the canonical surface, and an import has to name what the callee declared
        // ([ADR-0038]).
        //
        // [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
        let canonical = Arc::clone(&inputs.canonical);
        let types = Arc::clone(canonical.types(module)?);
        let mut functions = Vec::new();
        let mut bodies = Vec::new();

        for body in lowered.bodies() {
            let owner = body.owner();

            // A member of a class or of an impl is a function of the module too, though nothing
            // of the module's surface names it: a dictionary holds it ([ADR-0040]).
            //
            // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
            let (function_name, public) = match &owner.item {
                BodyLoc::Function(_) => {
                    let Some(entity) = owner.entity() else {
                        continue;
                    };
                    let Some(EntityData::Function(data)) =
                        lowered.item_tree().entity_data(entity.item.clone())
                    else {
                        return None;
                    };
                    let Some(function_name) = owner.item.name().map(ToString::to_string) else {
                        continue;
                    };

                    (function_name, data.visibility.is_public())
                },
                BodyLoc::Member(member) => {
                    let (owner_name, public) = match &member.owner {
                        MemberOwner::Class(class) => {
                            let public = class
                                .item
                                .data_in(lowered.item_tree())
                                .is_some_and(|data| data.visibility.is_public());

                            (class.item.name(), public)
                        },
                        MemberOwner::Impl(implementation) => {
                            let public = implementation
                                .item
                                .data_in(lowered.item_tree())
                                .is_some_and(|data| data.visibility.is_public());

                            (implementation.item.name(), public)
                        },
                    };
                    let Some(owner_name) = owner_name else {
                        continue;
                    };

                    (format!("{owner_name}::{}", member.name), public)
                },
                // A constant's body is a body, but it has no function ABI and nothing calls it:
                // it is not a function of the module, and neither is a function lifted out of it.
                BodyLoc::Const(_) => continue,
            };

            let lifted = self.mir_ssa_with(owner, &inputs)?;

            for mir_body in lifted.iter() {
                let Ty::Fn { params, ret } = &mir_body.ty else {
                    return None;
                };
                let signature = FnSignature {
                    params: params.clone(),
                    ret: ret.as_ref().clone(),
                };
                let mut param_names = mir_body.param_names.clone();

                // A lambda is entered with its environment first, which no name binds.
                if mir_body.is_lambda() {
                    param_names.insert(0, None);
                }

                let exported = matches!(mir_body.function, MirFunctionLoc::Entity(_)) && public;

                bodies.push(Arc::clone(mir_body));
                functions.push(ModuleFunction {
                    function: mir_body.function.clone(),
                    name: mir_body
                        .function
                        .name(&function_name, mir_body.name.as_ref()),
                    signature,
                    param_names,
                    exported,
                    body: Arc::clone(mir_body),
                });
            }
        }

        let local: BTreeSet<MirFunctionLoc> = functions
            .iter()
            .map(|function| function.function.clone())
            .collect();
        // The data types the code of the module names: the constructors it builds, the patterns
        // it matches, and the fields it reads. Their shapes are what the back end plans the
        // representation from, and a shape of another module is read through that module's
        // surface ([ADR-0040]).
        //
        // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
        let mut datas: BTreeMap<DataKey, DataTypes> = BTreeMap::new();

        for key in datas_of(&functions) {
            if datas.contains_key(&key) {
                continue;
            }

            // A data type a body declares is not in any module surface: the body's check is
            // what holds its shape ([ADR-0035]).
            //
            // [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
            let shape = match &key {
                DataKey::Module(data) => {
                    let types = canonical.types(data.module)?;

                    types.data(data)?.clone()
                },
                DataKey::Local(owner, id) => {
                    let checked = self.check(owner)?;

                    checked.local_data(*id)?.clone()
                },
            };

            datas.insert(key, shape);
        }

        let mut imports = Vec::new();
        let mut callees = BTreeMap::new();

        for function in callees_of(&functions) {
            if local.contains(&function) {
                continue;
            }

            let MirFunctionLoc::Entity(owner) = &function else {
                continue;
            };
            let Some(name) = import_name(&function) else {
                continue;
            };
            let module = owner.module;
            let module_name = self.module_name(module)?;
            let callee_types = canonical.types(module)?;

            callees.insert(module, Arc::clone(callee_types));

            // The signature a caller passes is the ABI one: the dictionaries of the callee's
            // constraints come first ([ADR-0037]). A member's signature takes the dictionary
            // of its class first, which is the receiver of a dictionary field ([ADR-0040]).
            //
            // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
            // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
            let ty = callee_types.abi_signature_of(&BodyEntityLoc {
                module,
                item: owner.item.clone(),
            })?;
            let Ty::Fn { params, ret } = &ty else {
                return None;
            };
            let entity = match &owner.item {
                BodyLoc::Function(loc) => {
                    Some(EntityLoc {
                        module,
                        item: loc.clone(),
                    })
                },
                BodyLoc::Const(_) | BodyLoc::Member(_) => None,
            };
            let external = entity.as_ref().is_some_and(|entity| {
                self.lower(module.0)
                    .is_some_and(|lowered| external_of(&lowered, entity))
            });

            imports.push(ModuleImport {
                function,
                entity,
                module: module_name,
                name,
                signature: FnSignature {
                    params: params.clone(),
                    ret: ret.as_ref().clone(),
                },
                external,
            });
        }

        let held = self
            .mir_modules
            .get(&module)
            .filter(|slot| {
                Arc::ptr_eq(&slot.lowered, &lowered)
                    && Arc::ptr_eq(&slot.types, &types)
                    && slot.builtins == builtins
                    && slot.bodies.len() == bodies.len()
                    && slot
                        .bodies
                        .iter()
                        .zip(&bodies)
                        .all(|(held, current)| Arc::ptr_eq(held, current))
                    && entries_are_the_same(&slot.callees, &callees)
                    && slot.value.datas == datas
            })
            .map(|slot| Arc::clone(&slot.value));
        let unit = Unit::Module(module);

        if let Some(value) = held {
            self.stats.consulted(Pass::MirModule, &unit, true, true);

            return Some(value);
        }

        self.stats.consulted(
            Pass::MirModule,
            &unit,
            self.mir_modules.contains_key(&module),
            false,
        );

        let started = self.ticking();
        let key_builtins = builtins.clone();
        let value = self.guarded(
            |driver| {
                format!(
                    "building the module of `{}`",
                    driver.unit_name(&Unit::Module(module)),
                )
            },
            || {
                ModuleMir {
                    name,
                    builtins,
                    imports,
                    functions,
                    datas,
                }
            },
        );

        self.stats.ran(Pass::MirModule, &unit, self.clock, started);

        let value = Arc::new(value?);

        // A module equal to the one the driver holds is the value it holds ([ADR-0008]).
        //
        // [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
        let value = match self.mir_modules.get(&module) {
            Some(slot) if *slot.value == *value => {
                self.stats.kept(Pass::MirModule, &unit);

                Arc::clone(&slot.value)
            },
            _ => value,
        };

        self.mir_modules.insert(module, ModuleMirSlot {
            lowered,
            types,
            builtins: key_builtins,
            bodies,
            callees,
            value: Arc::clone(&value),
        });

        Some(value)
    }
}

/// The data types the code of a module names.
fn datas_of(functions: &[ModuleFunction]) -> BTreeSet<DataKey> {
    let mut datas = BTreeSet::new();

    for function in functions {
        let origin = function.function.origin();

        for (_, block) in function.body.code().blocks.iter() {
            for stmt in &block.stmts {
                let StmtKind::Assign { rvalue, .. } = &stmt.kind;

                match rvalue {
                    Rvalue::Data { data, .. }
                    | Rvalue::Field { data, .. }
                    | Rvalue::IsConstructor { data, .. } => {
                        datas.insert(DataKey::of(data, origin));
                    },
                    _ => {},
                }
            }
        }
    }

    datas
}

/// The entities a call of a module names, whichever function of it wrote the call.
fn callees_of(functions: &[ModuleFunction]) -> BTreeSet<MirFunctionLoc> {
    let mut callees = BTreeSet::new();

    for function in functions {
        for (_, block) in function.body.code().blocks.iter() {
            for stmt in &block.stmts {
                let StmtKind::Assign { rvalue, .. } = &stmt.kind;

                match rvalue {
                    // A call of a function of another module, or of a member of one: a
                    // dictionary of this module holds the member as a function value
                    // ([ADR-0040]).
                    //
                    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
                    Rvalue::Call {
                        callee: Callee::Direct(callee @ MirFunctionLoc::Entity(owner)),
                        ..
                    }
                    | Rvalue::Function {
                        function: callee @ MirFunctionLoc::Entity(owner),
                    } => {
                        if matches!(owner.item, BodyLoc::Function(_) | BodyLoc::Member(_)) {
                            callees.insert(callee.clone());
                        }
                    },
                    _ => {},
                }
            }
        }
    }

    callees
}

/// The name a function of a module is known by outside it.
///
/// A function of an entity is its name; a member of a class or of an impl is named under the
/// class or the impl, the way the module numbers it ([ADR-0040]).
///
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn import_name(function: &MirFunctionLoc) -> Option<String> {
    let MirFunctionLoc::Entity(owner) = function else {
        return None;
    };

    match &owner.item {
        BodyLoc::Function(loc) => loc.name().map(ToString::to_string),
        BodyLoc::Member(member) => {
            let owner_name = match &member.owner {
                MemberOwner::Class(class) => class.item.name(),
                MemberOwner::Impl(implementation) => implementation.item.name(),
            }?;

            Some(format!("{owner_name}::{}", member.name))
        },
        BodyLoc::Const(_) => None,
    }
}

/// Whether the function is declared `#[extern]` in the module that declares it.
fn external_of(lowered: &Lowered, entity: &EntityLoc<FunctionLoc>) -> bool {
    let item = ItemLoc::Function(entity.item.clone());

    matches!(
        lowered.item_tree().entity_data(item),
        Some(EntityData::Function(data)) if data.attributes.external,
    )
}
