//! The HIR of a file: the surface of the module, its bodies, and where they are written.

use std::sync::Arc;

use mlkc_diagnostics::Diagnostic;
use mlkc_hir_def::{
    AdtLoc, BodyEntityLoc, BodyLoc, EntityData, EntityLoc, ImplBodyData, ImplLoc, ItemLoc,
    ItemLocLike, ItemTree, MemberLoc, MemberOwner, ModuleId, Name, Prelude, ProjectId, TypeRef,
    dump::TypePlace as DeclaredType,
};
use mlkc_lower::{LoweredBody, LoweringDiag, derive, lower_body, lower_module, syntax_at};
use mlkc_rowan::AstNode;
use mlkc_syntax::{AnyParameter, FunDecl, ModuleRoot, TextRange};
use mlkc_vfs::{FileId, RelPath};
use rustc_hash::FxHashMap;

use super::{Driver, Pass, Unit};

/// The HIR of one file, and where what it holds is written.
///
/// The HIR is the surface of a module, the bodies of the entities that own one, and the names
/// of the module; what it does not hold is a place in the file, and a host that marks a buffer
/// with a range needs one. The driver holds the HIR and the syntax it was lowered from, so it
/// is the one that says where a node of the HIR is written.
pub struct Lowered {
    /// The surface of the module: its entities, their names, and their data.
    item_tree: ItemTree,
    /// Where each entity of the surface is written, in the bytes of the file.
    items: FxHashMap<ItemLoc, TextRange>,
    /// Where the types the declarations of the module write are written, by the entity that
    /// writes them.
    types: FxHashMap<ItemLoc, TypePlaces>,
    /// The bodies of the module, in the order it declares them.
    bodies: Vec<ModuleBody>,
    /// What lowering reported, as a host renders it.
    diagnostics: Arc<[Diagnostic]>,
}

impl Lowered {
    /// Runs the passes that follow the parse.
    ///
    /// The HIR of a module is lowered in two steps, and this is both of them: the surface of
    /// the module, and then each body, from the declaration it is written in.
    ///
    /// `relative` is where the file of the module stands, which is what the module is called
    /// when it declares no path of its own: see [`Driver::module_path`].
    fn of(
        module: ModuleId,
        root: &ModuleRoot,
        prelude: &Prelude,
        projects: &[ProjectId],
        relative: &RelPath,
    ) -> Self {
        let lowered = lower_module(module, root, prelude, projects, relative);

        // An entity the module did not write --- a prelude import --- is written nowhere, and
        // a host is given no range for it.
        let items = lowered
            .item_tree
            .entities()
            .filter_map(|(loc, id)| {
                let entity = lowered.item_tree.entity(id);

                Some((loc, syntax_at(root, entity.syntax()?)?.text_trimmed_range()))
            })
            .collect();

        let types = lowered
            .item_tree
            .entities()
            .filter_map(|(loc, id)| {
                let entity = lowered.item_tree.entity(id);
                let declaration = FunDecl::cast(syntax_at(root, entity.syntax()?)?)?;

                Some((loc, TypePlaces::of(&declaration)))
            })
            .collect();

        let mut bodies: Vec<ModuleBody> = lowered
            .bodies
            .iter()
            .filter_map(|decl| {
                let scoped = scoped_names(&lowered.item_tree, &decl.owner);
                let body = lower_body(&lowered.item_tree, &decl.decl, &scoped)?;

                Some(ModuleBody {
                    owner: decl.owner.clone(),
                    body,
                })
            })
            .collect();

        // A derived impl has bodies no declaration writes: the clause generates them from the
        // data type ([ADR-0039]).
        //
        // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
        for (item, _) in lowered.item_tree.entities() {
            let Some(EntityData::Impl(data)) = lowered.item_tree.entity_data(item.clone()) else {
                continue;
            };

            if !data.derived {
                continue;
            }

            let Ok(implementation) = ImplLoc::try_from(item.clone()) else {
                continue;
            };
            let implementation = EntityLoc {
                module: lowered.item_tree.module(),
                item: implementation,
            };
            let Some(data_name) = derived_data_name(data) else {
                continue;
            };
            let Some((data_item, _)) = lowered
                .item_tree
                .entities()
                .find(|(item, _)| item.name() == Some(&data_name))
            else {
                continue;
            };
            let Ok(adt) = AdtLoc::try_from(data_item.clone()) else {
                continue;
            };
            let data = EntityLoc {
                module: lowered.item_tree.module(),
                item: adt,
            };
            let Some(member_name) =
                derive::derived_member(&lowered.item_tree, &data, &implementation)
            else {
                continue;
            };
            let Some(body) = derive::lower_derived(&lowered.item_tree, &data, &implementation)
            else {
                continue;
            };

            bodies.push(ModuleBody {
                owner: BodyEntityLoc {
                    module: lowered.item_tree.module(),
                    item: BodyLoc::Member(MemberLoc::new(
                        MemberOwner::Impl(implementation),
                        member_name,
                    )),
                },
                body,
            });
        }

        // What the module says of its surface is reported before what its bodies say,
        // which is the order the module is read in.
        let diagnostics = lowered
            .diagnostics
            .iter()
            .chain(bodies.iter().flat_map(|it| it.body.diagnostics.iter()))
            .map(LoweringDiag::to_diagnostic)
            .collect::<Vec<_>>();

        Self {
            item_tree: lowered.item_tree,
            items,
            types,
            bodies,
            diagnostics: Arc::from(diagnostics),
        }
    }

    /// The surface of the module: its entities, their names, and their data.
    pub fn item_tree(&self) -> &ItemTree {
        &self.item_tree
    }

    /// Where the entity this name denotes is written, if the driver found where it is.
    ///
    /// A name is what crosses a revision, and a range is where it was written in this one:
    /// the two are the driver's to join, since the HIR holds the name and the syntax holds
    /// the place.
    pub fn item_range(&self, item: &ItemLoc) -> Option<TextRange> {
        self.items.get(item).copied()
    }

    /// Where the type a declaration writes at this place is written, if it writes one there.
    ///
    /// A type is a value of the HIR rather than a node of it, and the declaration a host reads
    /// it in is what says where it is written: the type of the parameter at an index, or the
    /// type the declaration writes for its result.
    pub fn type_range(&self, item: &ItemLoc, place: DeclaredType) -> Option<TextRange> {
        let places = self.types.get(item)?;

        match place {
            DeclaredType::Parameter(index) => places.params.get(index).copied().flatten(),
            DeclaredType::Result => places.result,
        }
    }

    /// The bodies of the module, in the order it declares them.
    pub fn bodies(&self) -> &[ModuleBody] {
        &self.bodies
    }

    /// What lowering reported, as a host renders it.
    pub fn diagnostics(&self) -> &Arc<[Diagnostic]> {
        &self.diagnostics
    }
}

/// One body of a module, and the entity that owns it.
pub struct ModuleBody {
    /// The entity that owns the body.
    owner: BodyEntityLoc,
    /// The body itself, with where its nodes are written.
    body: LoweredBody,
}

impl ModuleBody {
    /// The entity that owns the body.
    pub fn owner(&self) -> &BodyEntityLoc {
        &self.owner
    }

    /// The body: its expressions, its patterns, its paths, and where they are written.
    pub fn body(&self) -> &LoweredBody {
        &self.body
    }
}

/// The name of the data type a derived impl's head applies the class to.
///
/// The head a clause generates is `Class[Data[params]]`, so the data is the last argument of
/// the class application ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
fn derived_data_name(data: &mlkc_hir_def::item_data::ImplData) -> Option<Name> {
    let TypeRef::Path(path) = data.head.as_ref()? else {
        return None;
    };
    let argument = match path.segments.last() {
        Some(segment) => segment.args.last()?,
        None => path.root_args.last()?,
    };
    let TypeRef::Path(application) = argument else {
        return None;
    };

    application.root.name().cloned()
}

/// The names a body knows that are not names of the module: the members of the class or impl
/// it belongs to, and the constraint binders of the declaration ([ADR-0036], [ADR-0037]).
///
/// A bare name that is one of them is not a name the module is missing; the check reads what it
/// denotes.
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
fn scoped_names(tree: &ItemTree, owner: &BodyEntityLoc) -> Vec<Name> {
    let mut names = member_names(tree, owner);

    // A member of an impl reads the binders of the impl's context as well as its own
    // ([ADR-0037]).
    //
    // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
    if let BodyLoc::Member(member) = &owner.item
        && let MemberOwner::Impl(implementation) = &member.owner
        && let Some(data) = implementation.item.data_in(tree)
    {
        names.extend(
            data.constraints
                .binders
                .iter()
                .map(|binder| binder.name.clone()),
        );
    }

    if let Some(constraints) = declaration_constraints(tree, owner) {
        names.extend(constraints.binders.iter().map(|binder| binder.name.clone()));
    }

    names
}

/// The constraint binders the declaration of `owner` writes, if the item tree holds them.
fn declaration_constraints<'a>(
    tree: &'a ItemTree,
    owner: &BodyEntityLoc,
) -> Option<&'a mlkc_hir_def::item_data::ConstraintListData> {
    match &owner.item {
        BodyLoc::Function(loc) => loc.data_in(tree).map(|data| &data.constraints),
        BodyLoc::Const(_) => None,
        BodyLoc::Member(member) => {
            match &member.owner {
                MemberOwner::Class(class) => {
                    class
                        .item
                        .data_in(tree)
                        .and_then(|data| {
                            data.members.iter().find(|candidate| {
                                candidate.name == member.name
                                    && candidate.disambiguator == member.disambiguator
                            })
                        })
                        .and_then(|candidate| {
                            match &candidate.data {
                                mlkc_hir_def::item_data::ClassMember::Function(function) => {
                                    Some(&function.constraints)
                                },
                                mlkc_hir_def::item_data::ClassMember::Assoc(_) => None,
                            }
                        })
                },
                MemberOwner::Impl(implementation) => {
                    implementation
                        .item
                        .data_in(tree)
                        .and_then(|data| {
                            match &data.body {
                                ImplBodyData::Members(members) => {
                                    members.iter().find(|candidate| {
                                        candidate.name == member.name
                                            && candidate.disambiguator == member.disambiguator
                                    })
                                },
                                ImplBodyData::Entry(_) => None,
                            }
                        })
                        .and_then(|candidate| {
                            match &candidate.data {
                                mlkc_hir_def::item_data::ImplMember::Function(function) => {
                                    Some(&function.constraints)
                                },
                                mlkc_hir_def::item_data::ImplMember::Assoc(_) => None,
                            }
                        })
                },
            }
        },
    }
}

/// The members of the class or impl a body belongs to, which the body names directly.
///
/// A function or a constant of the module declares no members: a bare name of its body is a
/// name of the module, and the lowering reports one that is neither ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn member_names(tree: &ItemTree, owner: &BodyEntityLoc) -> Vec<Name> {
    let BodyLoc::Member(member) = &owner.item else {
        return Vec::new();
    };

    match &member.owner {
        MemberOwner::Class(class) => {
            class.item.data_in(tree).map_or_else(Vec::new, |data| {
                data.members
                    .iter()
                    .map(|member| member.name.clone())
                    .collect()
            })
        },
        MemberOwner::Impl(implementation) => {
            implementation
                .item
                .data_in(tree)
                .map_or_else(Vec::new, |data| {
                    match &data.body {
                        ImplBodyData::Members(members) => {
                            members.iter().map(|member| member.name.clone()).collect()
                        },
                        ImplBodyData::Entry(_) => Vec::new(),
                    }
                })
        },
    }
}

/// Where the types of one declaration are written.
///
/// A signature is a value of the HIR, and where it was written is the declaration it was read
/// from: the type of a parameter is the annotation the parameter carries, and the result is
/// the type the declaration writes for it. A place the declaration writes no type at has none.
#[derive(Default)]
struct TypePlaces {
    /// The type of each parameter, by the index the declaration writes it at.
    params: Vec<Option<TextRange>>,
    /// The type the declaration writes for its result.
    result: Option<TextRange>,
}

impl TypePlaces {
    /// The places one declaration writes the types of its signature at.
    ///
    /// The i-th parameter of a signature is the i-th parameter of the declaration: a signature
    /// holds a parameter for every parameter the declaration wrote, the ones that broke
    /// included, which is what the lowering keeps the arity of a declaration for.
    fn of(declaration: &FunDecl) -> Self {
        let mut places = Self::default();

        if let Ok(parameters) = declaration.parameters() {
            places.params = parameters
                .items()
                .syntax()
                .children()
                .map(|node| {
                    let Some(AnyParameter::Parameter(parameter)) = AnyParameter::cast(node) else {
                        return None;
                    };

                    let ty = parameter.type_annotation()?.ty().ok()?;

                    Some(ty.syntax().text_trimmed_range())
                })
                .collect();
        }

        places.result = declaration
            .return_type_annotation()
            .and_then(|annotation| annotation.return_type().ok())
            .map(|ty| ty.syntax().text_trimmed_range());

        places
    }
}

impl Driver {
    /// The HIR of `file`, computed when the slot is missing or stale.
    ///
    /// `None` means there is nothing to lower: the file has no text, it was never parsed,
    /// the parse did not find a module in it, or the place of the file names no module.
    pub fn lower(&mut self, file: FileId) -> Option<Arc<Lowered>> {
        let unit = Unit::File(file);

        let Some(parse) = self.parse(file) else {
            self.stats.dropped(
                Pass::Lower,
                &unit,
                self.lowered.remove(&file).is_some() as usize,
            );

            return None;
        };

        // Where the module stands, which is what it is called when it declares no path of its
        // own. It is read before the slot is taken: the lowering holds the slot of the HIR
        // while it runs.
        let Some(relative) = self.module_path(ModuleId(file)) else {
            // The place names no file, and a place that names no file names no module: there
            // is no path to call one by, and nothing to lower it to.
            self.stats.dropped(
                Pass::Lower,
                &unit,
                self.lowered.remove(&file).is_some() as usize,
            );

            return None;
        };

        let version = self.file_version(file);
        let module = ModuleId(file);

        // The projects the module may name, which the lowering reads the name a type is rooted
        // at against ([ADR-0016]).
        //
        // [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
        let projects: Vec<ProjectId> = self.named_projects(module);

        Self::text_derived(
            &mut self.stats,
            self.clock,
            Pass::Lower,
            &mut self.lowered,
            file,
            version,
            || {
                let root = parse.module_root()?;

                // What the module is read with is the prelude of its project, which is the
                // prelude of the language for a module no project claims.
                let prelude = self.projects.prelude_of(module);

                Some(Arc::new(Lowered::of(
                    module,
                    &root,
                    prelude,
                    &projects,
                    relative.as_path(),
                )))
            },
        )
    }
}
