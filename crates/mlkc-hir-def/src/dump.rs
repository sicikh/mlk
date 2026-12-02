//! A reading of the HIR by a person, and by a diff.
//!
//! A dump holds one line per node: the id of the node, and its shape. A change to one node
//! is therefore a change to one line, and a snapshot of a dump is read as a diff --- which
//! is what a spec test of a lowering needs, since the HIR it produces is a graph of arenas,
//! and `Debug` of a graph prints positions a reader cannot follow.
//!
//! Names are printed as the names they are, not as the symbols behind them: `fun main` is
//! what a reader sees at both ends of a snapshot, and a name that is missing is printed as
//! `<missing>`. A path is printed as it was written, followed by what its base resolved to,
//! so a dump shows resolution as well as shape.
//!
//! A dump is a reading of one revision and nothing more: the ids it prints are the positions
//! of the arenas of that revision, and a name is the only thing in it that denotes the same
//! entity in the next one.
//!
//! The words are read twice: as text, which is what a snapshot of a dump holds, and as a tree
//! of lines ([`Node`]), which is what a host that folds what it is not reading and marks
//! a buffer by a line reads. A line of either reading says the same thing, and a line of
//! a tree that stands for a node of the HIR carries it ([`Target`]) so that a host can find
//! the syntax the node was read from.

use std::fmt::{self, Write as _};

use crate::{
    body::{Body, Expr, ExprId, Literal, Pat, PatArg, PatId},
    def_map::{ModuleScope, PerNs, ProjectDefMap},
    id::{
        BodyEntityLoc, BodyLoc, EntityLoc, ItemLoc, LocalConstId, LocalFunctionId, MemberOwner,
        ModuleId,
    },
    item_data::{
        AssocData, Attributes, ClassMember, ConstraintListData, DictionaryEntryData, EntityData,
        EntryData, FieldData, ImplBodyData, ImplMember, ModuleAttributes, RequiredFormulaData,
        Signature, Visibility,
    },
    item_tree::{Entity, ItemTree},
    name::Name,
    path::{PathAnchor, PathData, PathId, PathSegmentData},
    project_graph::ModuleLocator,
    type_ref::{TypeRef, TypeVarOwner},
};

/// The indentation of one level of a dump.
const INDENT: &str = "  ";

/// What a name that is not there is printed as.
const MISSING: &str = "<missing>";

/// What a line of a reading is about, since a line is what a host marks a buffer with.
///
/// A line that stands for no node of the HIR --- a section header, a field of a declaration ---
/// is about nothing, and a host marks nothing for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// An entity of the module: a function, a data type, an import.
    Item(ItemLoc),
    /// A type a declaration writes: the type of a parameter, or the type of a result.
    ///
    /// A type is a value of the HIR rather than a node of it, and where it is written is where
    /// the declaration writes it: the entity it is written in, and which of its types it is.
    Type {
        /// The entity the type is written in.
        item: ItemLoc,
        /// Which type of that declaration it is.
        place: TypePlace,
    },
    /// An expression of a body.
    Expr(ExprId),
    /// A pattern of a body.
    Pat(PatId),
}

/// A type a declaration writes, named by where the declaration writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypePlace {
    /// The type of a parameter, at the index the declaration writes it at.
    ///
    /// A signature holds a parameter for every parameter the declaration wrote, the ones that
    /// broke included, so the index of a signature is the index of the declaration.
    Parameter(usize),
    /// The type the declaration writes for its result.
    Result,
}

/// What a line of a reading is, which is what a host paints it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// The module itself, headed by the path it declares.
    Module,
    /// A body, headed by the entity that owns it.
    Body,
    /// A named part of a reading: `ITEM TREE`, `root`.
    Section,
    /// An entity of the module, or one declared inside a body.
    Item,
    /// One of the things an entity is: its visibility, its signature, the path of an import.
    Field,
    /// An expression of a body.
    Expr,
    /// A pattern of a body.
    Pat,
    /// A path of a body.
    Path,
}

/// One part of the text of a line.
///
/// A line says one thing unless a part of it says something a host paints differently from the
/// rest: the type a signature writes is a path, and a path reads the way a path reads wherever
/// it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The words of this part.
    pub text: String,
    /// What the words are, when they are not what the line is.
    pub kind: Option<NodeKind>,
}

impl Part {
    /// A part that says what its line says.
    fn plain(text: impl fmt::Display) -> Self {
        Self {
            text: text.to_string(),
            kind: None,
        }
    }

    /// A part that says something of its own kind.
    fn of(text: impl fmt::Display, kind: NodeKind) -> Self {
        Self {
            text: text.to_string(),
            kind: Some(kind),
        }
    }
}

/// A line of a reading, and the lines under it.
///
/// The text of a reading is these lines in order, each of them indented by the level it is at.
/// A host that shows a reading as a tree folds what it is not reading, and marks the source
/// a line stands for: [`Node::target`] is a node of the HIR, and the syntax it was read from
/// is what a file is marked by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// What the line says, as the parts a host paints.
    pub parts: Vec<Part>,
    /// What the line is, which is what a host paints it by.
    pub kind: NodeKind,
    /// The node of the HIR the line is about, if it is about one.
    pub target: Option<Target>,
    /// The node the line's own node resolves to, when it is a name that resolved to something:
    /// the entity or the import a path names, the binding a name of a body stands for.
    ///
    /// A line says what a node is, and a node that names another is what a reader follows when
    /// they ask where a name comes from: a host marks both ends of that walk, and the syntax
    /// of the target is a place in the same file it reads the line of.
    pub resolves: Option<Target>,
    /// The lines under it, in the order they are read.
    pub children: Vec<Node>,
}

impl Node {
    /// A line that says one thing.
    fn line(text: impl fmt::Display, kind: NodeKind) -> Self {
        Self {
            parts: vec![Part::plain(text)],
            kind,
            target: None,
            resolves: None,
            children: Vec::new(),
        }
    }

    /// A line that says one thing, and stands for a node of the HIR.
    fn marked(text: impl fmt::Display, kind: NodeKind, target: Target) -> Self {
        let mut line = Self::line(text, kind);
        line.target = Some(target);

        line
    }

    /// The text of the line, which is what a reading writes out.
    pub fn text(&self) -> String {
        self.parts.iter().map(|part| part.text.as_str()).collect()
    }
}

/// A reading of the item tree of a module.
///
/// The module is headed by the file it is read from and by the path it is called by,
/// and the entities follow in the order the module declares them, each of them headed by its
/// name and by the position it is at in the syntax, which is what a reader compares between
/// revisions.
pub fn item_tree(tree: &ItemTree) -> String {
    let module = tree.module();
    let mut dump = Dump::new();

    dump.line(module_line(tree, module));
    dump.blank();

    dump.section("ITEM TREE", |dump| {
        for (loc, id) in tree.entities() {
            let entity = tree.entity(id);
            dump.line(entity_line(&loc, entity));

            dump.depth += 1;
            dump.lines(&entity_data_lines(entity.data(), module, &loc));
            dump.depth -= 1;
        }
    });

    dump.render()
}

/// The line a reading of a module is headed by: the module, the path it is called by,
/// and what it says about itself as a whole.
fn module_line(tree: &ItemTree, module: ModuleId) -> String {
    let head = format!("MODULE #{} {}", module_index(module), tree.path());

    match module_attributes_text(tree.attributes()) {
        Some(attributes) => format!("{head}  {attributes}"),
        None => head,
    }
}

/// What a module says about itself as a whole, as the module writes it, if it says anything.
fn module_attributes_text(attributes: ModuleAttributes) -> Option<String> {
    if attributes.is_none() {
        return None;
    }

    let mut words = Vec::new();

    if attributes.no_prelude {
        words.push("#[no-prelude]");
    }

    Some(words.join(" "))
}

/// The line one entity of a module is headed by: what it is, and where it is written.
///
/// The position is what a reader compares between two revisions, since the entities of a
/// module are held in the order it declares them. An entity the module did not write --- a
/// prelude import --- has no place in the file, and the line says where it came from instead.
fn entity_line(loc: &ItemLoc, entity: &Entity) -> String {
    match entity.syntax() {
        Some(syntax) => format!("{loc:?}  @{syntax}"),
        None => format!("{loc:?}  prelude"),
    }
}

/// A reading of one body, headed by the name of the entity that owns it.
///
/// The owner is what a body is remembered by, since a body itself has no name,
/// and its module is what the paths of the body resolved against.
pub fn body(owner: &BodyEntityLoc, body: &Body) -> String {
    let module = owner.module();
    let mut dump = Dump::new();

    dump.line(format!(
        "BODY {:?} in module #{}",
        owner.item(),
        module_index(module),
    ));
    dump.blank();

    dump.line(format!("root {}", expr_ref(body.root())));

    dump.section("params", |dump| {
        for pat in body.params() {
            dump.line(pat_ref(*pat));
        }
    });

    dump.section("exprs", |dump| {
        for (id, expr) in body.exprs().iter() {
            dump.line(format!("{}  {}", expr_ref(id), expr_text(expr, module)));
        }
    });

    dump.section("pats", |dump| {
        for (id, pat) in body.pats().iter() {
            dump.line(format!("{}  {}", pat_ref(id), pat_text(pat)));
        }
    });

    dump.section("paths", |dump| {
        for (id, path) in body.paths().iter() {
            dump.line(format!("{}  {}", path_ref(id), path_resolved(path, module),));
        }
    });

    dump.section("functions", |dump| {
        for (id, data) in body.local_functions().iter() {
            let root = body.local_function_root(LocalFunctionId(id));
            dump.line(format!(
                "{}  {:?}  root {}",
                local_function_ref(id),
                data.name,
                root_text(root),
            ));

            dump.depth += 1;

            if !data.params.is_empty() {
                let params: Vec<String> = data.params.iter().map(|pat| pat_ref(*pat)).collect();
                dump.line(format!("params {}", params.join(", ")));
            }

            dump.lines(&signature_lines(&data.signature, module, None));
            dump.depth -= 1;
        }
    });

    dump.section("consts", |dump| {
        for (id, data) in body.local_consts().iter() {
            let root = body.local_const_root(LocalConstId(id));
            dump.line(format!(
                "{}  {:?}  root {}",
                local_const_ref(id),
                data.name,
                root_text(root),
            ));

            dump.depth += 1;
            if let Some(ty) = &data.ty {
                dump.line(format!("ty: {}", type_ref(ty, module)));
            }
            dump.depth -= 1;
        }
    });

    dump.render()
}

/// A reading of the resolution of a module: what each of its names denotes ([ADR-0016]).
///
/// The names follow in the order the module declares them, which is the order the scope holds
/// them, and under a name are the namespaces it denotes something in: an entity, with the
/// reach the name has in the module that holds it, or a module. A name that resolved to
/// nothing has no entry, and so has no line: what a reader is told about it is the diagnostic
/// of the resolution.
///
/// [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
pub fn resolution(scope: &ModuleScope) -> String {
    let mut dump = Dump::new();

    dump.section("SCOPE", |dump| {
        dump.tree(&resolution_nodes(scope));
    });

    dump.render()
}

/// The lines of a resolution, as a tree a host reads.
///
/// This is the reading [`resolution`] prints: a line per name, and the namespaces of the name
/// under it.
pub fn resolution_nodes(scope: &ModuleScope) -> Vec<Node> {
    scope
        .iter()
        .map(|(name, per_ns)| scope_node(name, per_ns))
        .collect()
}

/// A reading of the def map of a project: the resolution of every module of it.
///
/// A def map is the scopes of the modules of one project ([ADR-0016]), and each of them reads
/// the way the resolution of one module reads, headed by the module it is the scope of.
///
/// [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
pub fn def_map(map: &ProjectDefMap) -> String {
    let mut dump = Dump::new();

    dump.section("DEF MAP", |dump| {
        for (module, scope) in map.iter() {
            dump.line(format!("MODULE #{}", module_index(module)));

            dump.depth += 1;
            dump.tree(&resolution_nodes(scope));
            dump.depth -= 1;
        }
    });

    dump.render()
}

/// The line of one name of a resolved scope, and what the name denotes under it.
fn scope_node(name: &Name, per_ns: &PerNs) -> Node {
    let mut node = Node::line(name.as_str(), NodeKind::Item);

    if let Some((entity, reach)) = &per_ns.ty {
        node.children.push(Node::line(
            format!("ty: {}", entity_text(entity, *reach)),
            NodeKind::Field,
        ));
    }

    if let Some((entity, reach)) = &per_ns.value {
        node.children.push(Node::line(
            format!("value: {}", entity_text(entity, *reach)),
            NodeKind::Field,
        ));
    }

    if let Some((locator, reach)) = &per_ns.module {
        node.children.push(Node::line(
            format!("module: {}", locator_text(locator, *reach)),
            NodeKind::Field,
        ));
    }

    node
}

/// An entity a name of a scope denotes: the entity itself, the module it is in, and how far the
/// name reaches in the module that holds it.
fn entity_text(entity: &EntityLoc, reach: Visibility) -> String {
    format!(
        "{:?} in module #{} ({})",
        entity.item,
        module_index(entity.module),
        reach_text(reach),
    )
}

/// What a name that denotes a module, or a prefix of module paths, points at.
fn locator_text(locator: &ModuleLocator, reach: Visibility) -> String {
    match locator {
        ModuleLocator::Module(module) => {
            format!("module #{} ({})", module_index(*module), reach_text(reach))
        },
        ModuleLocator::Prefix { path, .. } => {
            format!("prefix {path} ({})", reach_text(reach))
        },
    }
}

/// How far a name reaches in the module that holds it, as the scope records it.
fn reach_text(reach: Visibility) -> &'static str {
    if reach.is_public() {
        "public"
    } else {
        "private"
    }
}

/// The lines of the item tree of a module, as a tree a host reads.
///
/// This is the reading [`item_tree`] prints, with what an entity is made of under the entity
/// rather than after it, and without the blank line a text holds: a host folds a line and the
/// lines under it, and a line that says nothing is not one of them.
pub fn item_tree_nodes(tree: &ItemTree) -> Vec<Node> {
    let module = tree.module();
    let mut nodes = vec![module_node(tree, module)];

    let items: Vec<Node> = tree
        .entities()
        .map(|(loc, id)| {
            let entity = tree.entity(id);
            let mut item = Node::marked(
                entity_line(&loc, entity),
                NodeKind::Item,
                Target::Item(loc.clone()),
            );
            item.children = entity_data_lines(entity.data(), module, &loc);

            item
        })
        .collect();

    if !items.is_empty() {
        let mut section = Node::line("ITEM TREE", NodeKind::Section);
        section.children = items;

        nodes.push(section);
    }

    nodes
}

/// The line a reading of a module is headed by.
fn module_node(tree: &ItemTree, module: ModuleId) -> Node {
    Node::line(module_line(tree, module), NodeKind::Module)
}

/// The lines of one body, as a tree a host reads.
///
/// The reading [`body`] prints is a line per node of the body, in the order the arenas hold
/// them, which is what a diff of two revisions is read for. A host that folds what it is not
/// reading wants the other shape, and a body is a graph of ids: an expression under the
/// expression that is made of it, and a pattern or a path under the expression it is written
/// at, so that what a person folds is a part of the body rather than a list of its nodes.
pub fn body_nodes(owner: &BodyEntityLoc, body: &Body) -> Node {
    let module = owner.module();
    let mut children = Vec::new();

    if !body.params().is_empty() {
        let mut params = Node::line("params", NodeKind::Section);
        params.children = body.params().iter().map(|id| pat_node(body, *id)).collect();

        children.push(params);
    }

    let mut root = Node::line("root", NodeKind::Section);
    root.children = vec![expr_node(body, module, body.root())];

    children.push(root);

    for (id, data) in body.local_functions().iter() {
        let mut inner: Vec<Node> = data.params.iter().map(|pat| pat_node(body, *pat)).collect();
        inner.extend(signature_lines(&data.signature, module, None));
        inner.push(root_node(
            body,
            module,
            body.local_function_root(LocalFunctionId(id)),
        ));

        let mut node = Node::line(
            format!("{}  {:?}", local_function_ref(id), data.name),
            NodeKind::Item,
        );
        node.children = inner;

        children.push(node);
    }

    for (id, data) in body.local_consts().iter() {
        let mut inner = Vec::new();

        if let Some(ty) = &data.ty {
            inner.push(type_line("ty", Some(ty), None, module));
        }

        inner.push(root_node(
            body,
            module,
            body.local_const_root(LocalConstId(id)),
        ));

        let mut node = Node::line(
            format!("{}  {:?}", local_const_ref(id), data.name),
            NodeKind::Item,
        );
        node.children = inner;

        children.push(node);
    }

    let mut node = Node::marked(
        format!(
            "BODY {:?} in module #{}",
            owner.item(),
            module_index(module)
        ),
        NodeKind::Body,
        body_target(owner),
    );
    node.children = children;

    node
}

/// What a body stands for in the module: the entity that owns it, or the class or impl a
/// method belongs to.
fn body_target(owner: &BodyEntityLoc) -> Target {
    match &owner.item {
        BodyLoc::Function(_) | BodyLoc::Const(_) => {
            Target::Item(owner.entity().expect("a module entity owns its body").item)
        },
        BodyLoc::Member(member) => {
            let item = match &member.owner {
                MemberOwner::Class(loc) => ItemLoc::Class(loc.item.clone()),
                MemberOwner::Impl(loc) => ItemLoc::Impl(loc.item.clone()),
            };

            Target::Item(item)
        },
    }
}

/// The root of an entity declared inside a body, and the expressions it is made of.
fn root_node(body: &Body, module: ModuleId, root: Option<ExprId>) -> Node {
    let mut node = Node::line(format!("root {}", root_text(root)), NodeKind::Section);
    node.target = root.map(Target::Expr);
    node.children = root
        .map(|id| vec![expr_node(body, module, id)])
        .unwrap_or_default();

    node
}

/// One expression of a body, with what it is made of under it.
fn expr_node(body: &Body, module: ModuleId, id: ExprId) -> Node {
    let mut children = Vec::new();

    match &body[id] {
        Expr::Missing | Expr::Literal(_) => {},
        // The line under an expression that is a name is about the expression: a path is a value
        // a body holds once however many places it is written in, and what a host marks for
        // a name is the place the expression writes it at.
        Expr::Path(path) => children.push(path_node(body, module, id, *path)),
        // A dictionary entry names a binder or an impl and writes only types: what the
        // expression is made of is the callee and the arguments ([ADR-0037]).
        //
        // [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
        Expr::Call {
            callee,
            args,
            dictionaries,
        } => {
            let _ = dictionaries;
            children.push(expr_node(body, module, *callee));
            children.extend(args.iter().map(|arg| expr_node(body, module, *arg)));
        },
        Expr::Field { receiver, .. } => children.push(expr_node(body, module, *receiver)),
        Expr::Binary { lhs, rhs, .. } => {
            children.push(expr_node(body, module, *lhs));
            children.push(expr_node(body, module, *rhs));
        },
        Expr::Unary { operand, .. } => children.push(expr_node(body, module, *operand)),
        Expr::Let {
            pat,
            expr,
            body: inner,
        } => {
            children.push(pat_node(body, *pat));
            children.push(expr_node(body, module, *expr));
            children.push(expr_node(body, module, *inner));
        },
        Expr::Lambda {
            params,
            body: inner,
            captures,
        } => {
            children.extend(params.iter().map(|param| pat_node(body, param.pat)));
            children.push(expr_node(body, module, *inner));
            children.extend(captures.iter().map(|pat| pat_node(body, *pat)));
        },
        // The items of a `local` are entities of the body and are read where the body reads
        // its entities; what the expression is made of is the expression after the `in`.
        Expr::Local { body: inner, .. } => children.push(expr_node(body, module, *inner)),
        Expr::If {
            cond,
            then_,
            arms,
            otherwise,
        } => {
            children.push(expr_node(body, module, *cond));
            children.push(expr_node(body, module, *then_));

            for arm in arms {
                children.push(expr_node(body, module, arm.cond));
                children.push(expr_node(body, module, arm.body));
            }

            if let Some(otherwise) = otherwise {
                children.push(expr_node(body, module, *otherwise));
            }
        },
        Expr::Match { scrutinee, arms } => {
            children.push(expr_node(body, module, *scrutinee));

            for arm in arms {
                children.push(pat_node(body, arm.pat));
                children.push(expr_node(body, module, arm.body));
            }
        },
    }

    let mut node = Node::marked(
        format!("{}  {}", expr_ref(id), expr_text(&body[id], module)),
        NodeKind::Expr,
        Target::Expr(id),
    );
    node.children = children;

    node
}

/// One pattern of a body.
fn pat_node(body: &Body, id: PatId) -> Node {
    Node::marked(
        format!("{}  {}", pat_ref(id), pat_text(&body[id])),
        NodeKind::Pat,
        Target::Pat(id),
    )
}

/// One path of a body, under the expression that writes it: the path, what its root denotes,
/// and what the path names.
///
/// The line says what the path is and what it names, and it stands for the expression that
/// writes it: a body holds one entry per path however many places the path is written in, so
/// where a name is is the expression, and the path is the value the expression names.
fn path_node(body: &Body, module: ModuleId, expr: ExprId, id: PathId) -> Node {
    let mut node = Node::marked(
        format!("{}  {}", path_ref(id), path_resolved(&body[id], module)),
        NodeKind::Path,
        Target::Expr(expr),
    );
    node.resolves = path_target(body, id);

    node
}

/// What a path names, when it names something the HIR points at.
fn path_target(body: &Body, id: PathId) -> Option<Target> {
    anchor_target(&body[id].anchor)
}

/// What a type names, when it is a path that resolved to something.
fn type_target(ty: &TypeRef) -> Option<Target> {
    match ty {
        TypeRef::Path(path) => anchor_target(&path.anchor),
        TypeRef::Impl { ty } => type_target(ty),
        TypeRef::Fn { .. } | TypeRef::Lam { .. } | TypeRef::Missing | TypeRef::Infer => None,
    }
}

/// What a path that resolved to something points at.
///
/// A path resolved to an entity of the module, to an entry of its import table, or to
/// a binding of the body: what a reader is told about besides the path itself is where the
/// name comes from. A path rooted at the project, one that resolved to an entity of another
/// module, and one that resolved to nothing point at no place in this file.
fn anchor_target(anchor: &PathAnchor) -> Option<Target> {
    match anchor {
        PathAnchor::Item(entity) => Some(Target::Item(entity.item.clone())),
        PathAnchor::Use(import) => Some(Target::Item(ItemLoc::Use(import.clone()))),
        PathAnchor::Binding(pat) => Some(Target::Pat(*pat)),
        PathAnchor::Local(_)
        | PathAnchor::TypeVar(_)
        | PathAnchor::Bound(_)
        | PathAnchor::Project(_)
        | PathAnchor::Unresolved => None,
    }
}

/// One line of what an entity is.
fn field_node(text: impl fmt::Display) -> Node {
    Node::line(text, NodeKind::Field)
}

/// The label a field line is written under: the name of a named field, and the position of a
/// positional one.
fn field_label(prefix: &str, field: &FieldData, index: usize) -> String {
    match &field.label {
        Some(label) => format!("{prefix} {label}"),
        None => format!("{prefix} #{index}"),
    }
}

/// The lines of the data of one entity.
fn entity_data_lines(data: &EntityData, module: ModuleId, item: &ItemLoc) -> Vec<Node> {
    let mut lines = Vec::new();
    lines.extend(attributes_line(data.attributes()));

    match data {
        EntityData::Function(data) => {
            lines.push(visibility_line(data.visibility));
            lines.extend(signature_lines(&data.signature, module, Some(item)));
        },
        EntityData::Adt(data) => {
            lines.push(visibility_line(data.visibility));

            for parameter in &data.parameters {
                lines.push(field_node(format!(
                    "parameter {}: {}",
                    parameter.name, parameter.kind,
                )));
            }

            for (index, field) in data.fields.iter().enumerate() {
                lines.push(type_line(
                    &field_label("header", field, index),
                    Some(&field.ty),
                    None,
                    module,
                ));
            }

            for constructor in &data.constructors {
                let mut marks = Vec::new();
                if constructor.primary {
                    marks.push("primary");
                }
                if !constructor.visibility.is_public() {
                    marks.push("private");
                }
                let marks = if marks.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", marks.join(", "))
                };
                lines.push(field_node(format!(
                    "constructor: {}{marks}",
                    constructor.name,
                )));

                for (index, field) in constructor.fields.iter().enumerate() {
                    lines.push(type_line(
                        &field_label("field", field, index),
                        Some(&field.ty),
                        None,
                        module,
                    ));
                }
            }

            if data.type_pattern {
                lines.push(field_node("type-pattern"));
            }
            if data.open {
                lines.push(field_node("open"));
            }
        },
        EntityData::Const(data) => {
            lines.push(visibility_line(data.visibility));
            if let Some(ty) = &data.ty {
                lines.push(type_line("ty", Some(ty), None, module));
            }
        },
        EntityData::Impl(data) => {
            lines.push(visibility_line(data.visibility));
            if data.explicit {
                lines.push(field_node("explicit"));
            }

            for parameter in &data.parameters {
                lines.push(field_node(format!(
                    "parameter {}: {}",
                    parameter.name, parameter.kind,
                )));
            }

            lines.extend(constraint_lines(&data.constraints, module));

            if let Some(head) = &data.head {
                lines.push(type_line("head", Some(head), None, module));
            }

            match &data.body {
                ImplBodyData::Members(members) => {
                    for member in members {
                        lines.extend(member_lines(&member.name, &member.data, module));
                    }
                },
                ImplBodyData::Entry(entry) => {
                    lines.push(field_node(format!("entry: {}", entry_text(entry, module))));
                },
            }
        },
        EntityData::Class(data) => {
            lines.push(visibility_line(data.visibility));

            for parameter in &data.parameters {
                lines.push(field_node(format!(
                    "parameter {}: {}",
                    parameter.name, parameter.kind,
                )));
            }

            for superclass in &data.superclasses {
                lines.push(type_line("superclass", Some(superclass), None, module));
            }

            for member in &data.members {
                lines.extend(class_member_lines(&member.name, &member.data, module));
            }

            if let Some(required) = &data.required {
                lines.push(field_node(format!("required: {}", required_text(required))));
            }
        },
        EntityData::Use(data) => {
            lines.push(field_node(format!("path: {}", *data.path)));
            if let Some(alias) = &data.alias {
                lines.push(field_node(format!("alias: {alias:?}")));
            }
            lines.push(visibility_line(data.visibility));
        },
        EntityData::Alias(data) => {
            lines.push(visibility_line(data.visibility));

            for parameter in &data.parameters {
                lines.push(field_node(format!(
                    "parameter {}: {}",
                    parameter.name, parameter.kind,
                )));
            }

            if let Some(ty) = &data.ty {
                lines.push(type_line("ty", Some(ty), None, module));
            }
        },
    }

    lines
}

/// The lines of one member of a class.
fn class_member_lines(name: &Name, member: &ClassMember, module: ModuleId) -> Vec<Node> {
    let mut lines = vec![field_node(format!("member {name}:"))];

    match member {
        ClassMember::Assoc(data) => lines.extend(assoc_lines(data, module)),
        ClassMember::Function(data) => lines.extend(function_member_lines(data, module)),
    }

    lines
}

/// The lines of one member of an impl.
fn member_lines(name: &Name, member: &ImplMember, module: ModuleId) -> Vec<Node> {
    let mut lines = vec![field_node(format!("member {name}:"))];

    match member {
        ImplMember::Assoc(data) => lines.extend(assoc_lines(data, module)),
        ImplMember::Function(data) => lines.extend(function_member_lines(data, module)),
    }

    lines
}

/// The lines of an associated type or a class alias.
fn assoc_lines(data: &AssocData, module: ModuleId) -> Vec<Node> {
    let mut lines = Vec::new();

    for parameter in &data.parameters {
        lines.push(field_node(format!(
            "binder {}: {}",
            parameter.name, parameter.kind,
        )));
    }

    match &data.ty {
        Some(ty) => lines.push(type_line("equation", Some(ty), None, module)),
        None => lines.push(field_node("associated type")),
    }

    lines
}

/// The lines of a method of a class or of an impl.
fn function_member_lines(data: &crate::item_data::FunctionData, module: ModuleId) -> Vec<Node> {
    let mut lines = Vec::new();

    for parameter in &data.type_parameters {
        lines.push(field_node(format!(
            "parameter {}: {}",
            parameter.name, parameter.kind,
        )));
    }

    lines.extend(constraint_lines(&data.constraints, module));
    lines.extend(signature_lines(&data.signature, module, None));

    lines
}

/// The lines of the constraints a declaration binds.
fn constraint_lines(constraints: &ConstraintListData, module: ModuleId) -> Vec<Node> {
    let mut lines = Vec::new();

    for binder in &constraints.binders {
        lines.push(type_line(
            &format!("constraint {}: class", binder.name),
            Some(&binder.ty),
            None,
            module,
        ));
    }

    for equation in &constraints.equations {
        lines.push(type_line("equation", Some(&equation.lhs), None, module));
        lines.push(type_line("reduces-to", Some(&equation.rhs), None, module));
    }

    lines
}

/// A dictionary expression as a reader of a dump reads it.
fn entry_text(entry: &EntryData, module: ModuleId) -> String {
    let mut text = format!("{}", entry.name);

    if !entry.type_args.is_empty() {
        text.push('[');

        for (index, arg) in entry.type_args.iter().enumerate() {
            if index > 0 {
                text.push_str(", ");
            }

            text.push_str(&type_ref(arg, module));
        }

        text.push(']');
    }

    if !entry.dictionaries.is_empty() {
        text.push('{');

        for (index, dictionary) in entry.dictionaries.iter().enumerate() {
            if index > 0 {
                text.push_str(", ");
            }

            text.push_str(&dictionary_text(dictionary, module));
        }

        text.push('}');
    }

    text
}

/// One dictionary of a list, as a reader of a dump reads it.
fn dictionary_text(dictionary: &DictionaryEntryData, module: ModuleId) -> String {
    match dictionary {
        DictionaryEntryData::Plain(entry) => entry_text(entry, module),
        DictionaryEntryData::Named { binder, entry } => {
            format!("{} = {}", binder, entry_text(entry, module))
        },
    }
}

/// A required formula as a reader of a dump reads it.
fn required_text(formula: &RequiredFormulaData) -> String {
    match formula {
        RequiredFormulaData::Name(name) => format!("{name}"),
        RequiredFormulaData::And(left, right) => {
            format!("({}, {})", required_text(left), required_text(right))
        },
        RequiredFormulaData::Or(left, right) => {
            format!("({} | {})", required_text(left), required_text(right))
        },
    }
}

/// The lines of a signature, parameters first.
///
/// A parameter is read as what its signature says of it, which is its type: what the
/// parameter binds is the pattern of the body, and the body of the function is where a dump
/// reads it.
///
/// A line of a signature is about a type the declaration wrote, and a type is a place of that
/// declaration: `item` is the entity the signature is of, and a signature a reader holds
/// without one --- the one of an entity declared inside a body --- points at nothing.
fn signature_lines(signature: &Signature, module: ModuleId, item: Option<&ItemLoc>) -> Vec<Node> {
    let mut lines = Vec::new();

    for (index, param) in signature.params.iter().enumerate() {
        let written = item.map(|item| (item, TypePlace::Parameter(index)));

        lines.push(type_line("param", param.ty.as_ref(), written, module));
    }

    if let Some(ret) = &signature.ret {
        let written = item.map(|item| (item, TypePlace::Result));

        lines.push(type_line("ret", Some(ret), written, module));
    }

    lines
}

/// One line that reads a type: the type as it was written, and what its paths name.
///
/// A type written as a path is read the way a path is read wherever it is written, and a type
/// that names nothing --- the `_` of an inferred type, a type that is not there --- is read as
/// what it is.
///
/// `written` says which type of a declaration the line reads, when the line is about one a
/// declaration writes: a signature a reader holds without a declaration --- the one of an
/// entity declared inside a body --- and a type the language has no declaration for yet have
/// no place to point at.
fn type_line(
    label: &str,
    ty: Option<&TypeRef>,
    written: Option<(&ItemLoc, TypePlace)>,
    module: ModuleId,
) -> Node {
    let mut parts = vec![Part::plain(label)];

    if let Some(ty) = ty {
        parts.push(Part::plain(": "));
        parts.push(type_part(ty, module));
    }

    Node {
        parts,
        kind: NodeKind::Field,
        target: match (written, ty) {
            (Some((item, place)), Some(_)) => {
                Some(Target::Type {
                    item: item.clone(),
                    place,
                })
            },
            _ => None,
        },
        resolves: ty.and_then(type_target),
        children: Vec::new(),
    }
}

/// A type as it is read: as a path, when it is one, and as what it is otherwise.
fn type_part(ty: &TypeRef, module: ModuleId) -> Part {
    match ty {
        TypeRef::Path(path) => Part::of(path_resolved(path, module), NodeKind::Path),
        TypeRef::Impl { .. }
        | TypeRef::Fn { .. }
        | TypeRef::Lam { .. }
        | TypeRef::Missing
        | TypeRef::Infer => Part::plain(type_ref(ty, module)),
    }
}

/// One line of the attributes of a declaration, if it carries any.
///
/// The line holds the attributes as the module writes them, since what a reader compares is
/// the source and the HIR it becomes.
fn attributes_line(attributes: Option<&Attributes>) -> Option<Node> {
    let attributes = attributes?;

    if attributes.is_none() {
        return None;
    }

    let mut words = Vec::new();

    if attributes.builtin {
        words.push("#[builtin]");
    }

    if attributes.external {
        words.push("#[extern]");
    }

    if attributes.entry {
        words.push("#[entry]");
    }

    if attributes.expect {
        words.push("#[expect]");
    }

    if attributes.actual {
        words.push("#[actual]");
    }

    Some(field_node(format!("attributes: {}", words.join(" "))))
}

/// One line of the visibility of an entity.
fn visibility_line(visibility: Visibility) -> Node {
    let word = if visibility.is_public() {
        "public"
    } else {
        "private"
    };

    field_node(format!("visibility: {word}"))
}

/// A type reference as it was written, and what its paths denote.
fn type_ref(ty: &TypeRef, module: ModuleId) -> String {
    match ty {
        TypeRef::Missing => MISSING.to_owned(),
        TypeRef::Infer => "_".to_owned(),
        TypeRef::Path(path) => path_resolved(path, module),
        TypeRef::Fn { params, ret } => {
            let params: Vec<String> = params.iter().map(|ty| type_ref(ty, module)).collect();

            format!("({}) -> {}", params.join(", "), type_ref(ret, module))
        },
        TypeRef::Lam { parameters, body } => {
            let parameters: Vec<String> = parameters
                .iter()
                .map(|parameter| format!("{}: {}", parameter.name, parameter.kind))
                .collect();

            format!(
                "fn[{}] => {}",
                parameters.join(", "),
                type_ref(body, module)
            )
        },
        TypeRef::Impl { ty } => format!("impl {}", type_ref(ty, module)),
    }
}

/// A path as it was written, and what its root denotes.
fn path_resolved(path: &PathData, module: ModuleId) -> String {
    format!(
        "{} -> {}",
        path_text(path, module),
        anchor_text(&path.anchor, module),
    )
}

/// A path as it was written, with the arguments written at it.
fn path_text(path: &PathData, module: ModuleId) -> String {
    let mut text = String::new();

    write!(text, "{}", path.root).expect("writing to a string to never fail");
    arguments_text(&mut text, &path.root_args, module);

    for segment in &path.segments {
        text.push_str("::");
        segment_text(&mut text, segment, module);
    }

    text
}

/// One segment of a path, with the arguments written at it.
fn segment_text(text: &mut String, segment: &PathSegmentData, module: ModuleId) {
    write!(text, "{:?}", segment.name).expect("writing to a string to never fail");
    arguments_text(text, &segment.args, module);
}

/// The type arguments written at one name of a path.
fn arguments_text(text: &mut String, args: &[TypeRef], module: ModuleId) {
    if args.is_empty() {
        return;
    }

    text.push('[');

    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            text.push_str(", ");
        }

        text.push_str(&type_ref(arg, module));
    }

    text.push(']');
}

/// What the base of a path denotes.
///
/// A target in the module the dump is of is written as the entity itself;
/// one in another module carries the module it is in, since both are readable and one of them
/// is surprising.
fn anchor_text(anchor: &PathAnchor, module: ModuleId) -> String {
    match anchor {
        PathAnchor::Item(loc) => item_text(loc, module),
        PathAnchor::Use(loc) => format!("{loc:?}"),
        PathAnchor::Local(id) => format!("local {id:?}"),
        PathAnchor::TypeVar(var) => {
            let owner = match &var.owner {
                TypeVarOwner::Entity(entity) => item_text(entity, module),
                TypeVarOwner::Member(member) => {
                    format!("member {}#{}", member.name, member.disambiguator)
                },
                TypeVarOwner::Local(local) => format!("local {local:?}"),
                TypeVarOwner::LocalMember(member) => format!("local {member:?}"),
            };

            format!("typevar {owner}[{}]", var.index)
        },
        PathAnchor::Bound(var) => format!("bound #{}", var.0),
        PathAnchor::Binding(pat) => format!("binding {}", pat_ref(*pat)),
        // The keyword names this very project, which the anchor holds no name of; a name at the
        // root is the name of the project it names.
        PathAnchor::Project(None) => "the project".to_owned(),
        PathAnchor::Project(Some(project)) => format!("the project {project}"),
        PathAnchor::Unresolved => "unresolved".to_owned(),
    }
}

/// An entity of the project, named by its module if the module is not the one being dumped.
fn item_text(loc: &EntityLoc, module: ModuleId) -> String {
    if loc.module == module {
        format!("{:?}", loc.item)
    } else {
        format!("{:?} in module #{}", loc.item, module_index(loc.module))
    }
}

/// The shape of one expression, as the ids it is made of.
fn expr_text(expr: &Expr, module: ModuleId) -> String {
    match expr {
        Expr::Missing => "missing".to_owned(),
        Expr::Path(id) => format!("path {}", path_ref(*id)),
        Expr::Literal(Literal::Int(value)) => format!("literal {value}"),
        Expr::Literal(Literal::Bool(value)) => format!("literal {value}"),
        Expr::Literal(Literal::Str(value)) => {
            let value: &str = value;
            format!("literal {value:?}")
        },
        Expr::Call {
            callee,
            args,
            dictionaries,
        } => {
            let args: Vec<String> = args.iter().map(|id| expr_ref(*id)).collect();
            let supplied = if dictionaries.is_empty() {
                String::new()
            } else {
                let entries: Vec<String> = dictionaries
                    .iter()
                    .map(|dictionary| dictionary_text(dictionary, module))
                    .collect();

                format!("{{{}}}", entries.join(", "))
            };

            format!("call {}{supplied} ({})", expr_ref(*callee), args.join(", "),)
        },
        Expr::Binary { lhs, op, rhs } => {
            format!("binary {} {op} {}", expr_ref(*lhs), expr_ref(*rhs))
        },
        Expr::Unary { op, operand } => format!("unary {op} {}", expr_ref(*operand)),
        Expr::Field { receiver, field } => {
            format!("field {} {field:?}", expr_ref(*receiver))
        },
        Expr::Let { pat, expr, body } => {
            format!(
                "let {} = {} in {}",
                pat_ref(*pat),
                expr_ref(*expr),
                expr_ref(*body),
            )
        },
        Expr::Lambda {
            params,
            body,
            captures,
        } => {
            let params: Vec<String> = params
                .iter()
                .map(|param| {
                    match &param.ty {
                        Some(ty) => format!("{}: {}", pat_ref(param.pat), type_ref(ty, module)),
                        None => pat_ref(param.pat),
                    }
                })
                .collect();
            let captures: Vec<String> = captures.iter().map(|id| pat_ref(*id)).collect();

            format!(
                "lambda ({}) -> {} captures ({})",
                params.join(", "),
                expr_ref(*body),
                captures.join(", "),
            )
        },
        Expr::Local { items, body } => {
            let items: Vec<String> = items.iter().map(|item| format!("{item:?}")).collect();

            format!("local ({}) in {}", items.join(", "), expr_ref(*body))
        },
        Expr::If {
            cond,
            then_,
            arms,
            otherwise,
        } => {
            let mut text = format!("if {} then {}", expr_ref(*cond), expr_ref(*then_));

            for arm in arms {
                let _ = write!(
                    text,
                    " elif {} then {}",
                    expr_ref(arm.cond),
                    expr_ref(arm.body),
                );
            }

            if let Some(otherwise) = otherwise {
                let _ = write!(text, " else {}", expr_ref(*otherwise));
            }

            text
        },
        Expr::Match { scrutinee, arms } => {
            let mut text = format!("match {} with", expr_ref(*scrutinee));

            for arm in arms {
                let _ = write!(text, " | {} => {}", pat_ref(arm.pat), expr_ref(arm.body));
            }

            text
        },
    }
}

/// The shape of one pattern.
fn pat_text(pat: &Pat) -> String {
    match pat {
        Pat::Missing => "missing".to_owned(),
        Pat::Wildcard => "_".to_owned(),
        Pat::Bind(name) => format!("bind {name:?}"),
        Pat::Literal(Literal::Int(value)) => format!("literal {value}"),
        Pat::Literal(Literal::Bool(value)) => format!("literal {value}"),
        Pat::Literal(Literal::Str(value)) => {
            let value: &str = value;
            format!("literal {value:?}")
        },
        Pat::Path(path) => format!("path {}", path_ref(*path)),
        Pat::Constructor { path, args } => {
            let args: Vec<String> = args
                .iter()
                .map(|arg| {
                    match arg {
                        PatArg::Positional(pat) => pat_ref(*pat),
                        PatArg::Named { name, pat } => format!("{name:?} = {}", pat_ref(*pat)),
                    }
                })
                .collect();

            format!("constructor {} ({})", path_ref(*path), args.join(", "))
        },
    }
}

/// The name of an expression or a pattern in the arena of a body.
fn expr_ref(id: crate::body::ExprId) -> String {
    format!("expr#{}", id.index())
}

/// The name of a pattern in the arena of a body.
fn pat_ref(id: crate::body::PatId) -> String {
    format!("pat#{}", id.index())
}

/// The name of a path in the arena of a body.
fn path_ref(id: crate::path::PathId) -> String {
    format!("path#{}", id.index())
}

/// The name of a function declared inside a body.
fn local_function_ref(id: mlkc_la_arena::Idx<crate::body::LocalFunctionData>) -> String {
    format!("fun#{}", id.index())
}

/// The name of a constant declared inside a body.
fn local_const_ref(id: mlkc_la_arena::Idx<crate::body::LocalConstData>) -> String {
    format!("const#{}", id.index())
}

/// The root of an entity declared inside a body, which every one of them has.
fn root_text(root: Option<crate::body::ExprId>) -> String {
    match root {
        Some(id) => expr_ref(id),
        None => "<none>".to_owned(),
    }
}

/// The number a module is known by in a dump.
fn module_index(module: ModuleId) -> u32 {
    module.0.index()
}

/// The text of a dump, written one line at a time.
#[derive(Default)]
struct Dump {
    lines: Vec<String>,
    depth: usize,
}

impl Dump {
    fn new() -> Self {
        Self::default()
    }

    /// A line at the current indentation.
    fn line(&mut self, text: impl fmt::Display) {
        let text = text.to_string();
        let line = self.indented(&text);

        self.lines.push(line);
    }

    /// Lines of a reading that was made apart from this one.
    fn lines(&mut self, lines: &[Node]) {
        for line in lines {
            self.line(line.text());
        }
    }

    /// Lines of a reading, and the lines under them, one level deeper each.
    fn tree(&mut self, lines: &[Node]) {
        for line in lines {
            self.line(line.text());

            if line.children.is_empty() {
                continue;
            }

            self.depth += 1;
            self.tree(&line.children);
            self.depth -= 1;
        }
    }

    /// An empty line, which separates the parts of a dump.
    fn blank(&mut self) {
        self.lines.push(String::new());
    }

    /// A named part, holding the lines the closure writes one level deeper.
    ///
    /// A part that holds nothing is left out, so that a dump shows what is there
    /// and a reader is not made to skip over what is not.
    fn section(&mut self, header: impl fmt::Display, lines: impl FnOnce(&mut Self)) {
        let start = self.lines.len();

        self.depth += 1;
        lines(self);
        self.depth -= 1;

        if self.lines.len() == start {
            return;
        }

        let header = self.indented(&header.to_string());
        self.lines.insert(start, header);
    }

    /// The text of one line, indented to the current depth.
    fn indented(&self, text: &str) -> String {
        let mut line = String::new();

        for _ in 0..self.depth {
            line.push_str(INDENT);
        }

        write!(line, "{text}").expect("writing to a string to never fail");

        line
    }

    /// The dump, as the text of a file.
    fn render(self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');

        text
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mlkc_intern::Interned;
    use mlkc_vfs::FileId;

    use super::{
        BodyEntityLoc, EntityData, EntityLoc, Expr, Literal, ModuleId, ModuleLocator, ModuleScope,
        Node, NodeKind, Part, PathAnchor, PathData, PerNs, ProjectDefMap, Signature, Target,
        TypePlace, TypeRef, Visibility, entity_data_lines, fmt::Write as _,
    };
    use crate::{
        Name,
        body::{BinaryOp, BodyBuilder, LocalConstData, LocalFunctionData, Pat},
        def_map::LocalScope,
        id::{BodyLoc, FunctionLoc, ItemKind, ItemLoc, UseLoc},
        item_data::{AdtData, Attributes, FunctionData, ImplData, ParamData},
        item_tree::{ItemSyntaxLoc, ItemTreeBuilder},
        path::{PathRoot, PlainPath, PlainPathId},
        project_graph::ProjectId,
    };

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    /// The path the test module is called by where a test says nothing else.
    fn main_path() -> PlainPathId {
        PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new("main")]))
    }

    /// A builder for the tree of the test module, called by where its file stands.
    fn builder() -> ItemTreeBuilder {
        ItemTreeBuilder::new(module(), main_path())
    }

    fn entity(name: &str, kind: ItemKind) -> EntityLoc {
        EntityLoc {
            module: module(),
            item: ItemLoc::new(kind, Some(Name::new(name)), 0),
        }
    }

    fn owner(name: &str) -> BodyEntityLoc {
        BodyEntityLoc {
            module: module(),
            item: BodyLoc::Function(
                FunctionLoc::try_from(ItemLoc::new(ItemKind::Function, Some(Name::new(name)), 0))
                    .expect("a function"),
            ),
        }
    }

    /// A type written as a path of one segment.
    fn type_path(name: &str, anchor: PathAnchor) -> TypeRef {
        TypeRef::Path(PathData::ident(Name::new(name), anchor))
    }

    #[test]
    fn an_item_tree_reads_as_the_module_declares_it() {
        let mut builder = builder();

        builder.declare(
            Some(Name::new("Int")),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("main")),
            EntityData::Function(FunctionData {
                attributes: Attributes::default(),
                visibility: Visibility::Private,
                signature: Signature {
                    params: vec![ParamData {
                        ty: Some(type_path("Int", PathAnchor::Unresolved)),
                    }],
                    ret: Some(type_path("Unit", PathAnchor::Unresolved)),
                },
                ..FunctionData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();

        // The path of `value` resolved against the names of the module, and the one of the
        // return type did not: the dump is where that difference is read.
        assert_eq!(
            crate::dump::item_tree(&tree),
            "\
MODULE #0 project::main

ITEM TREE
  data Int  @0
    visibility: public
  fun main  @1
    visibility: private
    param: Int -> data Int
    ret: Unit -> unresolved
"
        );
    }

    #[test]
    fn a_module_reads_as_the_path_it_declares_and_what_its_entities_carry() {
        let mut builder = builder();
        builder.set_path(PlainPathId::new(PlainPath::from_root(PathRoot::Project, [
            Name::new("main-module"),
        ])));

        builder.declare(
            Some(Name::new("Unit")),
            EntityData::Adt(AdtData {
                attributes: Attributes {
                    builtin: true,
                    external: false,
                    entry: false,
                    ..Attributes::default()
                },
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );
        builder.declare(
            Some(Name::new("println-int")),
            EntityData::Function(FunctionData {
                attributes: Attributes {
                    builtin: false,
                    external: true,
                    entry: false,
                    ..Attributes::default()
                },
                visibility: Visibility::Private,
                signature: Signature {
                    params: vec![ParamData {
                        ty: Some(type_path("Int", PathAnchor::Unresolved)),
                    }],
                    ret: Some(type_path("Unit", PathAnchor::Unresolved)),
                },
                ..FunctionData::default()
            }),
            ItemSyntaxLoc::root().child(1),
        );

        let tree = builder.finish();

        assert_eq!(
            crate::dump::item_tree(&tree),
            "\
MODULE #0 project::main-module

ITEM TREE
  data Unit  @0
    attributes: #[builtin]
    visibility: public
  fun println-int  @1
    attributes: #[extern]
    visibility: private
    param: Int -> unresolved
    ret: Unit -> data Unit
"
        );
    }

    #[test]
    fn a_name_that_is_not_there_is_read_as_a_word() {
        let mut builder = builder();

        // An entity with no name of its own, and two whose names the syntax does not have:
        // the second of the two is not the same entity as the first, and a dump says so.
        builder.declare(
            None,
            EntityData::Impl(ImplData::default()),
            ItemSyntaxLoc::root().child(0),
        );

        for slot in 1..3 {
            builder.declare(
                Some(Name::missing()),
                EntityData::Function(FunctionData {
                    attributes: Attributes::default(),
                    visibility: Visibility::Private,
                    signature: Signature::default(),
                    ..FunctionData::default()
                }),
                ItemSyntaxLoc::root().child(slot),
            );
        }

        let tree = builder.finish();

        assert_eq!(
            crate::dump::item_tree(&tree),
            "\
MODULE #0 project::main

ITEM TREE
  impl <anon>#0  @0
    visibility: private
  fun <missing>  @1
    visibility: private
  fun <missing>#1  @2
    visibility: private
"
        );
    }

    #[test]
    fn a_body_reads_as_the_ids_its_nodes_are_made_of() {
        let mut builder = BodyBuilder::new();

        // `let _ = g(42, unknown) in g(42, unknown)`.
        let callee = builder.intern_path(PathData::ident(
            Name::new("g"),
            PathAnchor::Item(entity("g", ItemKind::Function)),
        ));
        let callee = builder.alloc_expr(Expr::Path(callee));
        let value = builder.alloc_expr(Expr::Literal(Literal::Int(42)));
        let unknown = builder.intern_path(PathData::ident(
            Name::new("unknown"),
            PathAnchor::Unresolved,
        ));
        let unknown = builder.alloc_expr(Expr::Path(unknown));
        let call = builder.alloc_expr(Expr::Call {
            callee,
            args: vec![value, unknown],
            dictionaries: Vec::new(),
        });

        let param = builder.alloc_pat(Pat::Bind(Name::new("x")));
        builder.push_param(param);

        let ignored = builder.alloc_pat(Pat::Wildcard);
        let root = builder.alloc_expr(Expr::Let {
            pat: ignored,
            expr: call,
            body: call,
        });
        builder.set_root(root);

        let helper_param = builder.alloc_pat(Pat::Wildcard);
        let helper = builder.declare_local_function(LocalFunctionData {
            name: Name::new("helper"),
            signature: Signature {
                params: vec![ParamData {
                    ty: Some(type_path(
                        "Int",
                        PathAnchor::Item(entity("Int", ItemKind::Adt)),
                    )),
                }],
                ret: Some(TypeRef::Infer),
            },
            params: vec![helper_param],
        });
        let literal = builder.alloc_expr(Expr::Literal(Literal::Int(7)));
        builder.set_local_function_root(helper, literal);

        let body = builder.finish(&LocalScope::default());

        assert_eq!(
            crate::dump::body(&owner("main"), &body),
            "\
BODY fun main in module #0

root expr#4
params
  pat#0
exprs
  expr#0  path path#0
  expr#1  literal 42
  expr#2  path path#1
  expr#3  call expr#0 (expr#1, expr#2)
  expr#4  let pat#1 = expr#3 in expr#3
  expr#5  literal 7
pats
  pat#0  bind x
  pat#1  _
  pat#2  _
paths
  path#0  g -> fun g
  path#1  unknown -> unresolved
functions
  fun#0  helper  root expr#5
    params pat#2
    param: Int -> data Int
    ret: _
"
        );
    }

    #[test]
    fn the_nodes_of_a_body_are_read_one_line_each() {
        let mut builder = BodyBuilder::new();

        let missing = builder.alloc_expr(Expr::Missing);
        let text = builder.alloc_expr(Expr::Literal(Literal::Str(Interned::new_str("say \"hi\""))));
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: missing,
            op: BinaryOp::Add,
            rhs: text,
        });
        let field = builder.alloc_expr(Expr::Field {
            receiver: sum,
            field: Name::new("port"),
        });
        builder.set_root(field);

        let body = builder.finish(&LocalScope::default());

        assert_eq!(
            crate::dump::body(&owner("f"), &body),
            "\
BODY fun f in module #0

root expr#3
exprs
  expr#0  missing
  expr#1  literal \"say \\\"hi\\\"\"
  expr#2  binary expr#0 + expr#1
  expr#3  field expr#2 port
"
        );
    }

    #[test]
    fn the_consts_of_a_body_are_read_with_their_roots() {
        let mut builder = BodyBuilder::new();

        let constant = builder.declare_local_const(LocalConstData {
            name: Name::new("pi"),
            ty: Some(type_path("Float", PathAnchor::Unresolved)),
        });
        let literal = builder.alloc_expr(Expr::Literal(Literal::Int(3)));
        builder.set_local_const_root(constant, literal);
        builder.set_root(literal);

        let body = builder.finish(&LocalScope::default());

        assert_eq!(
            crate::dump::body(&owner("pi"), &body),
            "\
BODY fun pi in module #0

root expr#0
exprs
  expr#0  literal 3
consts
  const#0  pi  root expr#0
    ty: Float -> unresolved
"
        );
    }

    #[test]
    fn the_tree_of_an_item_tree_holds_what_an_entity_is() {
        let mut builder = builder();
        builder.set_path(PlainPathId::new(PlainPath::from_root(PathRoot::Project, [
            Name::new("main-module"),
        ])));
        builder.declare(
            Some(Name::new("Unit")),
            EntityData::Adt(AdtData {
                attributes: Attributes::default(),
                visibility: Visibility::Public,
                ..AdtData::default()
            }),
            ItemSyntaxLoc::root().child(0),
        );

        let tree = builder.finish();
        let nodes = crate::dump::item_tree_nodes(&tree);

        assert_eq!(nodes[0].text(), "MODULE #0 project::main-module");
        assert_eq!(nodes[0].kind, NodeKind::Module);
        assert_eq!(nodes[0].target, None);

        let items = &nodes[1];

        assert_eq!(items.text(), "ITEM TREE");
        assert_eq!(items.kind, NodeKind::Section);

        let unit = &items.children[0];

        assert_eq!(unit.text(), "data Unit  @0");
        assert_eq!(unit.kind, NodeKind::Item);
        assert_eq!(
            unit.target,
            Some(Target::Item(ItemLoc::new(
                ItemKind::Adt,
                Some(Name::new("Unit")),
                0,
            ))),
            "a line about an entity stands for the entity"
        );
        assert_eq!(unit.children.len(), 1);
        assert_eq!(unit.children[0].text(), "visibility: public");
        assert_eq!(unit.children[0].kind, NodeKind::Field);
        assert_eq!(unit.children[0].target, None, "a field is about nothing");
    }

    #[test]
    fn the_tree_of_a_body_holds_what_an_expression_is_made_of() {
        let mut builder = BodyBuilder::new();

        let one = builder.alloc_expr(Expr::Literal(Literal::Int(1)));
        let two = builder.alloc_expr(Expr::Literal(Literal::Int(2)));
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: one,
            op: BinaryOp::Add,
            rhs: two,
        });
        builder.set_root(sum);

        let owner = owner("f");
        let node = crate::dump::body_nodes(&owner, &builder.finish(&LocalScope::default()));

        assert_eq!(node.text(), "BODY fun f in module #0");
        assert_eq!(node.kind, NodeKind::Body);
        assert_eq!(
            node.target,
            Some(Target::Item(
                owner.entity().expect("a module entity owns its body").item,
            )),
            "a body stands for the declaration it is written in"
        );
        assert_eq!(
            tree_text(&node),
            "\
BODY fun f in module #0
  root
    expr#2  binary expr#0 + expr#1
      expr#0  literal 1
      expr#1  literal 2
"
        );
    }

    #[test]
    fn a_line_of_a_signature_is_about_a_type_of_the_declaration() {
        let function =
            FunctionLoc::try_from(ItemLoc::new(ItemKind::Function, Some(Name::new("f")), 0))
                .expect("a function");
        let imported = UseLoc::try_from(ItemLoc::new(ItemKind::Use, Some(Name::new("Int")), 0))
            .expect("a use");

        let data = EntityData::Function(FunctionData {
            attributes: Attributes::default(),
            visibility: Visibility::Private,
            signature: Signature {
                params: vec![ParamData {
                    ty: Some(type_path("Int", PathAnchor::Use(imported.clone()))),
                }],
                ret: Some(TypeRef::Infer),
            },
            ..FunctionData::default()
        });

        let lines = entity_data_lines(&data, module(), &ItemLoc::Function(function.clone()));

        let param = &lines[1];

        assert_eq!(param.text(), "param: Int -> use Int");
        assert_eq!(
            param.parts,
            vec![
                Part::plain("param"),
                Part::plain(": "),
                Part::of("Int -> use Int", NodeKind::Path),
            ],
            "the type of a parameter reads as a path, and the label of the line does not"
        );
        assert_eq!(
            param.target,
            Some(Target::Type {
                item: ItemLoc::Function(function),
                place: TypePlace::Parameter(0),
            }),
            "a line of a signature is about the type the declaration wrote"
        );
        assert_eq!(
            param.resolves,
            Some(Target::Item(ItemLoc::Use(imported))),
            "and the type names what the import brought in"
        );

        let ret = &lines[2];

        assert_eq!(ret.text(), "ret: _");
        assert_eq!(
            ret.resolves, None,
            "a type that names nothing resolves to nothing"
        );
    }

    #[test]
    fn a_path_of_a_body_says_what_it_resolved_to() {
        let mut builder = BodyBuilder::new();

        let entity = EntityLoc {
            module: module(),
            item: ItemLoc::new(ItemKind::Function, Some(Name::new("f")), 0),
        };
        let pat = builder.alloc_pat(Pat::Bind(Name::new("x")));
        let bound = builder.intern_path(PathData::ident(Name::new("x"), PathAnchor::Binding(pat)));
        let named = builder.intern_path(PathData::ident(
            Name::new("f"),
            PathAnchor::Item(entity.clone()),
        ));

        let callee_expr = builder.alloc_expr(Expr::Path(named));
        let argument_expr = builder.alloc_expr(Expr::Path(bound));
        let call = builder.alloc_expr(Expr::Call {
            callee: callee_expr,
            args: vec![argument_expr],
            dictionaries: Vec::new(),
        });
        builder.set_root(call);

        let node = crate::dump::body_nodes(&owner("f"), &builder.finish(&LocalScope::default()));
        let call = &node.children[0].children[0];
        // An expression reads one level above the path it is written as: the line of the
        // expression says which expression it is, and the line of the path below it says what
        // the path names. The line of a path stands for the expression that writes it, which is
        // the place the name is at.
        let callee = &call.children[0].children[0];
        let argument = &call.children[1].children[0];

        assert_eq!(callee.target, Some(Target::Expr(callee_expr)));
        assert_eq!(
            callee.resolves,
            Some(Target::Item(entity.item)),
            "a path that names an entity of the module points at the entity"
        );
        assert_eq!(argument.target, Some(Target::Expr(argument_expr)));
        assert_eq!(
            argument.resolves,
            Some(Target::Pat(pat)),
            "a path that names a binding points at the binding"
        );
    }

    #[test]
    fn a_path_written_twice_reads_as_the_expression_that_writes_it() {
        let mut builder = BodyBuilder::new();

        // `x + x`: one path, written twice.
        let pat = builder.alloc_pat(Pat::Bind(Name::new("x")));
        let bound = builder.intern_path(PathData::ident(Name::new("x"), PathAnchor::Binding(pat)));
        let first = builder.alloc_expr(Expr::Path(bound));
        let second = builder.alloc_expr(Expr::Path(bound));
        let sum = builder.alloc_expr(Expr::Binary {
            lhs: first,
            rhs: second,
            op: BinaryOp::Add,
        });
        builder.set_root(sum);

        let node = crate::dump::body_nodes(&owner("f"), &builder.finish(&LocalScope::default()));
        let sum = &node.children[0].children[0];

        // Both names are one path of the body, and each line says so: what tells the lines apart
        // is the expression each of them stands for.
        let first_line = &sum.children[0].children[0];
        let second_line = &sum.children[1].children[0];

        assert_eq!(first_line.text(), second_line.text());
        assert_eq!(first_line.target, Some(Target::Expr(first)));
        assert_eq!(second_line.target, Some(Target::Expr(second)));
        assert_eq!(first_line.resolves, Some(Target::Pat(pat)));
        assert_eq!(second_line.resolves, Some(Target::Pat(pat)));
    }

    #[test]
    fn a_resolution_reads_as_a_line_per_name() {
        let mut scope = ModuleScope::default();

        scope.insert(Name::new("Point"), PerNs {
            ty: Some((entity("Point", ItemKind::Adt), Visibility::Public)),
            value: Some((entity("Point", ItemKind::Function), Visibility::Private)),
            module: None,
            class: None,
            implementation: None,
        });
        scope.insert(Name::new("data"), PerNs {
            module: Some((
                ModuleLocator::Prefix {
                    project: ProjectId::new("the-project"),
                    path: PlainPathId::new(PlainPath::from_root(PathRoot::Project, [Name::new(
                        "data",
                    )])),
                },
                Visibility::Private,
            )),
            ..PerNs::default()
        });

        assert_eq!(
            crate::dump::resolution(&scope),
            "\
SCOPE
  Point
    ty: data Point in module #0 (public)
    value: fun Point in module #0 (private)
  data
    module: prefix project::data (private)
",
        );
    }

    #[test]
    fn a_def_map_reads_as_the_resolution_of_every_module() {
        let mut map = ProjectDefMap::default();

        map.set(
            ModuleId(FileId::from_raw(1)),
            Arc::new(ModuleScope::default()),
        );

        assert_eq!(crate::dump::def_map(&map), "DEF MAP\n  MODULE #1\n");
    }

    /// The lines of a tree of a reading, indented by what they are under.
    fn tree_text(node: &Node) -> String {
        let mut text = String::new();

        write_tree(&mut text, node, 0);

        text
    }

    fn write_tree(text: &mut String, node: &Node, depth: usize) {
        for _ in 0..depth {
            text.push_str("  ");
        }

        writeln!(text, "{}", node.text()).expect("writing to a string to never fail");

        for child in &node.children {
            write_tree(text, child, depth + 1);
        }
    }
}
