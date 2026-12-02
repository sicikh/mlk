//! The surface of one module: the items it declares, and the bodies they own.

use mlkc_hir_def::{
    AdtData, AdtLoc, AliasData, AssocData, Attributes, BodyEntityLoc, BodyLoc, ClassData,
    ClassMember, ClassMemberData, ConstraintListData, ConstructorData, DeriveData, EntityData,
    EntityLoc, FieldData, FunctionData, FunctionLoc, ImplBodyData, ImplData, ImplMember,
    ImplMemberData, ItemLoc, ItemSyntaxLoc, ItemTree, ItemTreeBuilder, Kind, LocalTarget,
    ModuleAttributes, ModuleId, Name, PathAnchor, PathData, PathRoot, PlainPath, PlainPathId,
    Prelude, ProjectId, RequiredFormulaData, TypeParameterData, TypeRef, UseData, UseLoc,
    Visibility,
};
use mlkc_rowan::{AstNode, AstSeparatedList};
use mlkc_span::Span;
use mlkc_syntax::{
    AdtDecl, AdtField, AdtFields, AssocTypeDecl, AttributeList, ClassDecl,
    ClassMember as ClassMemberSyntax, Constraint, ConstraintList, Constructor as ConstructorSyntax,
    DeriveEntry, DerivingClause, FunDecl, ImplBody as ImplBodySyntax, ImplDecl,
    ImplMember as ImplMemberSyntax, ModuleItem, ModuleRoot,
    RequiredFormula as RequiredFormulaSyntax, SyntaxNode, Type as TypeSyntax, TypeAliasDecl,
    TypeParameters, UseDecl, UseGroupItem, UseTree,
};
use mlkc_vfs::{FileId, RelPath};

use crate::{
    BodyDecl, LoweredModule, LoweringDiag, LoweringError, decl, path,
    path::WrittenName,
    syntax::{self, item_position, syntax_at},
    ty,
};

/// One field of a data type as the lowering reads it, with where it is written.
struct LoweredField {
    data: FieldData,
    span: Span,
    positional: bool,
}

/// One constructor of a data type as the lowering reads it, with where its name is written.
struct LoweredConstructor {
    name: Name,
    name_span: Span,
    visibility: Visibility,
    fields: Vec<LoweredField>,
}

/// One parameter of a data type as the lowering reads it, with where its name is written.
struct LoweredTypeParameter {
    data: TypeParameterData,
    name_span: Span,
}

/// Whether a name begins with an uppercase letter.
///
/// A constructor begins with an uppercase letter and a binding does not, which is what tells
/// the two apart where both are written as a name. A name the case convention calls caseless
/// --- one whose first letter has no case --- is not cased ([ADR-0035]).
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
fn is_cased(name: &Name) -> bool {
    name.as_str().chars().next().is_some_and(char::is_uppercase)
}

/// A formula over the members of a class, as the `required` declaration writes it.
///
/// The tree follows the precedence of the language: `,` is conjunction and binds tighter than
/// `|`, which is disjunction ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
fn required_formula(formula: &RequiredFormulaSyntax) -> RequiredFormulaData {
    match formula {
        RequiredFormulaSyntax::RequiredName(name) => {
            RequiredFormulaData::Name(syntax::name(name.name()))
        },
        RequiredFormulaSyntax::RequiredGroup(group) => required_operand(group.formula()),
        RequiredFormulaSyntax::RequiredConjunction(and) => {
            RequiredFormulaData::And(
                Box::new(required_operand(and.lhs())),
                Box::new(required_operand(and.rhs())),
            )
        },
        RequiredFormulaSyntax::RequiredDisjunction(or) => {
            RequiredFormulaData::Or(
                Box::new(required_operand(or.lhs())),
                Box::new(required_operand(or.rhs())),
            )
        },
    }
}

/// One operand of a formula, which a mistake leaves as the name that is not there.
fn required_operand(
    formula: mlkc_rowan::SyntaxResult<RequiredFormulaSyntax>,
) -> RequiredFormulaData {
    formula.map_or_else(
        |_| RequiredFormulaData::Name(Name::missing()),
        |formula| required_formula(&formula),
    )
}

/// Lowers the items of `root` into the item tree of `module`.
///
/// `prelude` is what the module is given without writing it: the imports of the prelude are
/// declared after the items of the module, so that what the module says of itself is what its
/// names denote ([ADR-0011][adr-0011]).
///
/// `projects` is the projects the module may name: the projects the project it belongs to depends
/// on, or every project of the world for a module that belongs to no project ([ADR-0016]). What a
/// module calls its own project by is the keyword `project`, and not a name. A name written where
/// a type belongs that is neither a name of the module nor one of those projects is what the
/// module is told about ([`unresolved`]).
///
/// `relative` is where the file of the module stands: the path of the file under the root of
/// the project it is in, or the name of the file itself when it stands in none. It is what the
/// module is called when it declares no path of its own, and it names a file: a caller that
/// holds a place that names none has no module to lower, and is told so loudly rather than
/// handed a module called by a name that is not there. The driver filters such files out
/// before it lowers anything.
///
/// [adr-0011]: ../../docs/adr/0011-module-prelude.md
/// [adr-0016]: ../../docs/adr/0016-inter-module-resolution.md
pub(crate) fn lower(
    module: ModuleId,
    root: &ModuleRoot,
    prelude: &Prelude,
    projects: &[ProjectId],
    relative: &RelPath,
) -> LoweredModule {
    let file = module.0;
    let mut builder = ItemTreeBuilder::new(module, PlainPathId::new(module_path(relative)));

    // The projects the module may name are recorded before the items are read: a path rooted at
    // one of them is anchored to it as the path is built ([ADR-0016]).
    //
    // [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
    builder.set_projects(projects);

    let mut lowering = ItemLowering {
        root,
        file,
        module,
        builder,
        diagnostics: Vec::new(),
        bodies: Vec::new(),
        names: Vec::new(),
    };

    let attributes = lowering.preamble();
    lowering.items();
    lowering.prelude(prelude, attributes);

    let item_tree = lowering.builder.finish();

    // A rule about the names of a module as a whole is checked once all of them are known:
    // whether an import repeats a declaration is not a question about the order the two were
    // written in, and the two of them are in the tree by now.
    let mut diagnostics = lowering.diagnostics;
    diagnostics.extend(path::unresolved(&lowering.names, &item_tree, file));
    diagnostics.extend(imports_of_declared_names(&item_tree, root, file));

    // A reader reads a module from its top, and what lowering found is read the same way: the
    // rules are checked in the order the declarations are walked, and the mistakes are ordered
    // by where they are written rather than by when they were found. The order is therefore
    // the same however the checking of a rule is arranged, and a diff of a module reads in the
    // order of the module.
    diagnostics.sort_by_key(|diagnostic| diagnostic.span().range.start());

    LoweredModule {
        item_tree,
        diagnostics,
        bodies: lowering.bodies,
    }
}

/// The path a module is called by, read from where its file stands in its project.
///
/// The names of a module are the names of the directories its file is under, and the name of
/// the file itself: the file `lib/arith.mlk` of a project is the module `project::lib::arith`.
/// The path is rooted at the project, which is what the file stands in, and the extension of
/// the file is not a name of the module: it is what says that the file is a file of the
/// language.
///
/// # Panics
///
/// Panics if the place names no file --- the root of a file system, pushed as if it were a
/// file --- since a module is a file, and a path that names no file names no module. The
/// driver keeps such files out of the lowering, so a caller that hands one over is a bug.
fn module_path(relative: &RelPath) -> PlainPath {
    let file = relative.as_utf8_path();

    // The name of the file, without the extension of it, is the last name of the module.
    let stem = file
        .file_stem()
        .expect("the place of a module to name a file");
    let mut names = vec![Name::new(stem)];

    // And the names before it are the names of the directories the file is under, from the
    // innermost outwards, which is the order the path is walked in.
    let mut directory = file.parent();

    while let Some(place) = directory {
        // What stands before the file and is not a name --- the root of the file system, or
        // nothing at all --- is where the project is, and a path is rooted at the project
        // rather than at a name of it.
        let Some(name) = place.file_name() else {
            break;
        };

        names.push(Name::new(name));
        directory = place.parent();
    }

    // A path is written outermost first, and the names were read the other way round.
    names.reverse();

    PlainPath::from_root(PathRoot::Project, names)
}

/// The names that an import brings in and the module declares.
///
/// A name means one thing in a module, and a module that both imports a name and declares one
/// of it says two: what a use of the name means is the declaration, which is what the module
/// wrote itself, and the import of it is what a reader is told about --- so the diagnostic
/// points at the import, wherever in the module it is written.
fn imports_of_declared_names(
    tree: &ItemTree,
    root: &ModuleRoot,
    file: FileId,
) -> Vec<LoweringDiag> {
    let mut diagnostics = Vec::new();

    for (name, entry) in tree.scope().iter() {
        let Some(import) = &entry.import else {
            continue;
        };

        // An import is in the way of every namespace: which one it lands in is what the import
        // resolves to, so a declaration in any namespace is a declaration of its name.
        let Some((_, declared)) = entry.iter().next() else {
            continue;
        };

        // A namespace holds an entity of the module: an import is held apart from them.
        let LocalTarget::Item(declaration) = declared else {
            continue;
        };

        let Some(node) = declared_import(tree, root, import) else {
            continue;
        };

        let error = LoweringError::ImportOfDeclaredName {
            name: name.clone(),
            declaration: declaration.clone(),
        };

        diagnostics.push(LoweringDiag::new(error, syntax::span(file, &node)));
    }

    diagnostics
}

/// The syntax of an import, found by the position the item tree recorded for it.
fn declared_import(tree: &ItemTree, root: &ModuleRoot, import: &UseLoc) -> Option<SyntaxNode> {
    let position = tree.syntax_loc(ItemLoc::Use(import.clone()))?;

    syntax_at(root, position)
}

/// What a list of attributes is read into.
///
/// A declaration and a module both carry attributes, and the rule about them is the same for
/// both: one the language has no meaning for is a mistake, and one written twice says no more
/// than one written once. What differs is where they are read into, which is this.
trait FromAttributes: Default {
    /// Reads one attribute into what it means, and returns whether the language has it.
    fn insert(&mut self, name: &Name) -> bool;

    /// Whether the attributes already hold the one of that name.
    fn contains(&self, name: &Name) -> bool;
}

impl FromAttributes for Attributes {
    fn insert(&mut self, name: &Name) -> bool {
        Attributes::insert(self, name)
    }

    fn contains(&self, name: &Name) -> bool {
        Attributes::contains(self, name)
    }
}

impl FromAttributes for ModuleAttributes {
    fn insert(&mut self, name: &Name) -> bool {
        ModuleAttributes::insert(self, name)
    }

    fn contains(&self, name: &Name) -> bool {
        ModuleAttributes::contains(self, name)
    }
}

/// The lowering of the items of one module.
struct ItemLowering<'a> {
    root: &'a ModuleRoot,
    file: FileId,
    module: ModuleId,
    builder: ItemTreeBuilder,
    diagnostics: Vec<LoweringDiag>,
    bodies: Vec<BodyDecl>,
    /// The names the types of the module are written with, in the order they are written.
    ///
    /// What the module knows of them is read once the module is whole ([`unresolved`]), since
    /// a name declared after the type that writes it is a name of the module all the same.
    names: Vec<WrittenName>,
}

impl ItemLowering<'_> {
    /// Records what the preamble of the module says: its path, and what it says about itself
    /// as a whole, which is what the caller gets back.
    ///
    /// A module that declares no path --- one with no preamble, or one whose path the parser
    /// could not read --- keeps the place of its file for a name: the builder was given it,
    /// and where a file stands is the canonical path of the module.
    fn preamble(&mut self) -> ModuleAttributes {
        // What the module says about itself is read whether or not the path is there: a
        // preamble whose path could not be read still says what it says of the module.
        let (attributes, declared) = match self.root.preamble() {
            Some(preamble) => {
                let attributes = self.attributes(&preamble.attributes());
                self.builder.set_attributes(attributes);

                // A preamble whose path the parser could not read declares nothing: a path of no
                // segments names nothing, and the parse is what reported the mistake.
                let declared = preamble.name().ok().map(|path| {
                    self.plain_path(&path);

                    path::plain(&path)
                });

                (attributes, declared)
            },
            None => (ModuleAttributes::default(), None),
        };

        // What the module declares is what it is called: the place of the file was the name
        // until now, and a declared path replaces it.
        if let Some(path) = declared {
            self.builder.set_path(PlainPathId::new(path));
        }

        attributes
    }

    /// Declares the imports the prelude brings into the module.
    ///
    /// The prelude is declared after the items of the module, and that order is the whole of
    /// the shadowing rule: what the module declares or imports first is what its names denote,
    /// so a prelude import that finds a name taken is quietly not what the name denotes. A
    /// module that says `#[no-prelude]` is given nothing at all.
    fn prelude(&mut self, prelude: &Prelude, attributes: ModuleAttributes) {
        if attributes.no_prelude {
            return;
        }

        for import in prelude.imports() {
            self.builder.declare_prelude(import);
        }
    }

    /// Declares every item of the module, in the order it is written.
    fn items(&mut self) {
        let list = self.root.items().syntax().clone();

        for node in list.children() {
            let position = item_position(&list, &node);

            // An item the parser could not read is what the parse reported, and the HIR holds
            // what the module does say: a broken item says nothing.
            match ModuleItem::cast(node) {
                Some(ModuleItem::FunDecl(decl)) => self.function(&decl, position),
                Some(ModuleItem::AdtDecl(decl)) => self.adt(&decl, position),
                Some(ModuleItem::TypeAliasDecl(decl)) => self.alias(&decl, position),
                Some(ModuleItem::ClassDecl(decl)) => self.class(&decl, position),
                Some(ModuleItem::ImplDecl(decl)) => self.implementation(&decl, position),
                Some(ModuleItem::UseDecl(decl)) => self.import(&decl, position),
                Some(ModuleItem::BogusDecl(_)) | None => {},
            }
        }
    }

    /// Declares one function, and remembers the body it owns.
    fn function(&mut self, decl: &FunDecl, position: ItemSyntaxLoc) {
        let attributes = self.attributes(&decl.attributes());
        let visibility = decl::visibility(decl.visibility_token());
        let name = syntax::name(decl.name());
        let parameters = self.type_parameters(decl.type_parameters());

        self.repeated_type_parameters(&name, &parameters);
        self.written_names(decl);

        let mut parameters: Vec<_> = parameters
            .into_iter()
            .map(|parameter| parameter.data)
            .collect();
        let mut signature = decl::signature(decl, self.file, &mut self.diagnostics);
        let mut constraints = decl::constraints(decl, self.file, &mut self.diagnostics);

        decl::impl_arguments(
            decl,
            &name,
            &mut signature,
            &mut parameters,
            &mut constraints,
            self.file,
            &mut self.diagnostics,
        );

        let data = EntityData::Function(FunctionData {
            attributes,
            visibility,
            signature,
            has_body: decl.body().is_some(),
            type_parameters: parameters,
            constraints,
        });

        let loc = self.entity(decl.syntax(), position, Some(name), data);
        let function = FunctionLoc::try_from(loc.item.clone()).expect("a function is a function");

        self.function_rules(decl, &function, attributes, visibility);

        // The declaration is an item of the module whether it has a body or not: what a
        // function without one is, is its signature, and what owns a body is the entity.
        if decl.body().is_some() {
            let owner = BodyEntityLoc::try_from(loc).expect("a function owns a body");

            self.bodies.push(BodyDecl {
                owner,
                decl: decl.clone(),
            });
        }
    }

    /// Remembers the names the signature of a function is written with.
    ///
    /// The types of a signature are the surface the module shows, and the names they are rooted
    /// at are what the module has to know: what it knows of them is read once the module is
    /// whole ([`unresolved`]).
    fn written_names(&mut self, decl: &FunDecl) {
        self.written_function_names(decl, &[]);
    }

    /// Remembers the names the signature of a function is written with, with the names of the
    /// entity that encloses it bound: a class's parameters or an impl's.
    fn written_function_names(&mut self, decl: &FunDecl, outer_bound: &[Name]) {
        let mut bound = outer_bound.to_vec();

        if let Some(parameters) = decl.type_parameters() {
            for parameter in parameters
                .parameters()
                .iter()
                .filter_map(|parameter| parameter.ok())
            {
                bound.push(syntax::name(parameter.name()));
            }
        }

        for parameter in decl::parameters(decl).into_iter().flatten() {
            let Some(ty) = parameter
                .type_annotation()
                .and_then(|annotation| annotation.ty().ok())
            else {
                continue;
            };

            path::written_names(ty.syntax(), &bound, &mut self.names);
        }

        if let Some(ty) = decl
            .return_type_annotation()
            .and_then(|annotation| annotation.return_type().ok())
        {
            path::written_names(ty.syntax(), &bound, &mut self.names);
        }
    }

    /// Remembers the names the constraints of a declaration are written with.
    fn written_constraint_names(&mut self, list: &ConstraintList, bound: &[Name]) {
        for node in list.constraints().syntax().children() {
            let Some(constraint) = Constraint::cast(node) else {
                continue;
            };

            match constraint {
                Constraint::ConstraintBinder(binder) => {
                    if let Ok(ty) = binder.ty() {
                        path::written_names(ty.syntax(), bound, &mut self.names);
                    }
                },
                Constraint::ConstraintEquation(equation) => {
                    if let Ok(lhs) = equation.lhs() {
                        path::written_names(lhs.syntax(), bound, &mut self.names);
                    }

                    if let Ok(rhs) = equation.rhs() {
                        path::written_names(rhs.syntax(), bound, &mut self.names);
                    }
                },
            }
        }
    }

    /// Reports what the language asks of the function itself: what its parameters say of it,
    /// what its attributes say of it, and what a caller of it needs.
    ///
    /// What the module says is checked as the module says it rather than by a pass that
    /// follows: a mistake that the surface alone decides is one a reader is told about before
    /// anything is built on top of it.
    fn function_rules(
        &mut self,
        decl: &FunDecl,
        function: &FunctionLoc,
        attributes: Attributes,
        visibility: Visibility,
    ) {
        self.repeated_parameters(decl, function);

        // An external function is implemented outside the project, so a body of it here is a
        // body that nothing would call, and the module says two things at once.
        if attributes.external
            && let Some(body) = decl.body()
        {
            let error = LoweringError::ExternFunctionHasBody {
                function: function.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, body.syntax()));

            self.diagnostics.push(diagnostic);
        }

        // A builtin is a function the compiler implements, and the declaration of it is what
        // puts its name in the scope of the module: a body here is one nothing calls either.
        if attributes.builtin
            && let Some(body) = decl.body()
        {
            let error = LoweringError::BuiltinFunctionHasBody {
                function: function.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, body.syntax()));

            self.diagnostics.push(diagnostic);
        }

        // An entry point is where a program begins: the host calls it from outside the module,
        // and a function the module keeps to itself is one nothing outside it can call.
        if attributes.entry && !visibility.is_public() {
            let error = LoweringError::EntryFunctionNotPublic {
                function: function.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, decl.syntax()));

            self.diagnostics.push(diagnostic);
        }

        // An entry point is a function the program writes: `#[extern]` implements a function
        // outside the project, and `#[builtin]` in the compiler, so neither is where a person's
        // program begins.
        if attributes.entry && (attributes.external || attributes.builtin) {
            let error = LoweringError::EntryFunctionNotWritten {
                function: function.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, decl.syntax()));

            self.diagnostics.push(diagnostic);
        }

        // A caller of a public function depends on the surface of its module, so the surface
        // has to say what the function takes and gives back ([ADR-0004]).
        //
        // [ADR-0004]: ../../docs/adr/0004-module-system.md
        if !visibility.is_public() {
            return;
        }

        let parameters = decl.parameters().ok();

        if decl.return_type_annotation().is_none() {
            // The annotation belongs where the parameters end, and an empty range there is
            // what a reader reads as the place to put it.
            let scope = parameters.as_ref().map_or_else(
                || decl.syntax().clone(),
                |parameters| parameters.syntax().clone(),
            );
            let error = LoweringError::PublicFunctionWithoutResult {
                function: function.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::after(self.file, &scope));

            self.diagnostics.push(diagnostic);
        }

        for parameter in decl::parameters(decl) {
            // A parameter the parser could not read is what the parse reported.
            let Some(parameter) = parameter else {
                continue;
            };

            if parameter.type_annotation().is_some() {
                continue;
            }

            let error = LoweringError::PublicParameterWithoutType {
                function: function.clone(),
                parameter: decl::parameter_name(&parameter),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, parameter.syntax()));

            self.diagnostics.push(diagnostic);
        }
    }

    /// Reports a parameter that binds a name another parameter of the function binds.
    ///
    /// A name a body reads is one name, and the parameters of a function are what the body
    /// binds it to: two parameters written under one name are two arguments a reader cannot
    /// tell apart, and the diagnostic is about the second of them, wherever in the list it is
    /// written. A parameter that binds no name is in the way of nothing.
    fn repeated_parameters(&mut self, decl: &FunDecl, function: &FunctionLoc) {
        let mut bound: Vec<Name> = Vec::new();

        for parameter in decl::parameters(decl) {
            // A parameter the parser could not read is what the parse reported.
            let Some(parameter) = parameter else {
                continue;
            };

            // A parameter that binds no name is in the way of nothing: a wildcard binds
            // nothing for a name to repeat.
            let Some(name) = decl::parameter_name(&parameter) else {
                continue;
            };

            if !bound.contains(&name) {
                bound.push(name);
                continue;
            }

            let error = LoweringError::DuplicateParameterName {
                function: function.clone(),
                name,
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, parameter.syntax()));

            self.diagnostics.push(diagnostic);
        }
    }

    /// Declares one data type.
    ///
    /// A field list written after the name is a header when constructors follow it, and the
    /// fields of a short-form constructor when none does. The constructors after the `=` are
    /// the alternatives of the type, and a short-form declaration has one constructor named
    /// after the type.
    ///
    /// The flags of the data type are read from what is declared: a public type with exactly
    /// one private constructor whose name is cased exposes a type pattern, and one whose private
    /// constructors the public surface does not cover is open ([ADR-0035]).
    ///
    /// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
    fn adt(&mut self, decl: &AdtDecl, position: ItemSyntaxLoc) {
        let attributes = self.attributes(&decl.attributes());
        let visibility = decl::visibility(decl.visibility_token());
        let data_name = syntax::name(decl.name());
        let parameters = self.adt_parameters(decl);

        self.repeated_data_parameters(&data_name, &parameters);

        let header = if decl.constructors().is_some() {
            decl.fields()
                .map_or_else(Vec::new, |fields| self.adt_fields(&fields))
        } else {
            Vec::new()
        };

        let mut constructors = Vec::new();

        match decl.constructors() {
            Some(alternatives) => {
                for constructor in alternatives
                    .constructors()
                    .iter()
                    .filter_map(|ctor| ctor.ok())
                {
                    constructors.push(self.adt_constructor(&constructor, visibility));
                }
            },
            // A short form has one constructor named after the type, and its fields are the
            // ones written after the name.
            None => {
                if let Some(fields) = decl.fields() {
                    let fields = self.adt_fields(&fields);
                    constructors.push(LoweredConstructor {
                        name: data_name.clone(),
                        name_span: self.name_span(decl.name(), decl.syntax()),
                        visibility,
                        fields,
                    });
                }
            },
        }

        self.repeated_constructor_names(&data_name, &constructors);
        self.cased_constructors(&data_name, &constructors);
        self.header_fields(&data_name, &header);

        let header_labels: Vec<Name> = header
            .iter()
            .filter_map(|field| field.data.label.clone())
            .collect();

        for constructor in &constructors {
            self.constructor_fields(&data_name, constructor, &header_labels, header.is_empty());
        }

        let any_private = constructors
            .iter()
            .any(|constructor| !constructor.visibility.is_public());
        let sole_private = constructors.len() == 1 && any_private;
        let type_pattern = visibility.is_public() && sole_private && is_cased(&data_name);
        let open = visibility.is_public() && any_private && !type_pattern;
        let derives = decl
            .deriving()
            .map_or_else(Vec::new, |clause| self.derives(&clause, visibility));
        let derived_impls = derives.clone();
        let parameters: Vec<TypeParameterData> = parameters
            .iter()
            .map(|parameter| parameter.data.clone())
            .collect();

        let adt_data = AdtData {
            attributes,
            visibility,
            parameters: parameters.clone(),
            fields: header.into_iter().map(|field| field.data).collect(),
            constructors: constructors
                .into_iter()
                .map(|constructor| {
                    ConstructorData {
                        primary: constructor.name == data_name,
                        name: constructor.name,
                        visibility: constructor.visibility,
                        fields: constructor
                            .fields
                            .into_iter()
                            .map(|field| field.data)
                            .collect(),
                    }
                })
                .collect(),
            open,
            type_pattern,
            derives,
        };

        // What each clause generates: the dictionaries the body needs, and the member it
        // writes. The clause is read before the data type is an entity, and the generated body
        // is lowered from the same declaration ([ADR-0039]).
        //
        // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
        let mut generated: Vec<(DeriveData, ConstraintListData, Vec<ImplMemberData>)> =
            Vec::with_capacity(derived_impls.len());

        for derive in &derived_impls {
            let shape = crate::derive::Derived {
                name: &data_name,
                data: &adt_data,
                class: &derive.class,
                explicit: &derive.constraints.binders,
            };

            if !shape.is_supported() {
                if let Some(class) = shape.class_name() {
                    let error = LoweringError::UnsupportedDerive { class };
                    let diagnostic =
                        LoweringDiag::new(error, syntax::span(self.file, decl.syntax()));

                    self.diagnostics.push(diagnostic);
                }

                continue;
            }

            let mut constraints = ConstraintListData {
                binders: shape.context(),
                equations: derive.constraints.equations.clone(),
            };

            constraints
                .binders
                .extend(derive.constraints.binders.iter().cloned());

            let members: Vec<ImplMemberData> = shape.member().into_iter().collect();

            generated.push((derive.clone(), constraints, members));
        }

        let data = EntityData::Adt(adt_data);
        let loc = self.entity(
            decl.syntax(),
            position.clone(),
            Some(data_name.clone()),
            data,
        );
        let adt = AdtLoc::try_from(loc.item).expect("a data type is a data type");

        for (derive, constraints, members) in generated {
            let head = derive_head(&derive.class, &data_name, &parameters);

            self.entity(
                decl.syntax(),
                position.clone(),
                Some(derive.name.clone()),
                EntityData::Impl(ImplData {
                    attributes: Attributes::default(),
                    visibility: derive.visibility,
                    explicit: false,
                    derived: true,
                    parameters: parameters.clone(),
                    constraints,
                    head: Some(head),
                    body: ImplBodyData::Members(members),
                }),
            );
        }

        // An entry point is a function, and a data type is not where a program begins.
        if attributes.entry {
            let error = LoweringError::EntryAdt { adt: adt.clone() };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, decl.syntax()));

            self.diagnostics.push(diagnostic);
        }

        // An external data type is one the project does not declare, and the language has not
        // decided how a module says that yet.
        if attributes.external {
            let error = LoweringError::ExternAdt { adt };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, decl.syntax()));

            self.diagnostics.push(diagnostic);
        }
    }

    /// Lowers the parameters a data type declares.
    fn adt_parameters(&mut self, decl: &AdtDecl) -> Vec<LoweredTypeParameter> {
        self.type_parameters(decl.parameters())
    }

    /// Lowers a type alias: its parameters and the type it stands for ([ADR-0034], [ADR-0041]).
    ///
    /// [ADR-0034]: ../../docs/adr/0034-canonical-type-language.md
    /// [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
    fn alias(&mut self, decl: &TypeAliasDecl, position: ItemSyntaxLoc) {
        let attributes = self.attributes(&decl.attributes());
        let visibility = decl::visibility(decl.visibility_token());
        let name = syntax::name(decl.name());
        let parameters = self.type_parameters(decl.parameters());

        self.repeated_alias_parameters(&name, &parameters);

        // The names of the right side are read by the resolution, once the parameters of the
        // alias are the type variables of its body: a name of a parameter is not a name the
        // module has to know ([ADR-0041]).
        //
        // [ADR-0041]: ../../docs/adr/0041-alias-expansion-in-the-surface.md
        let data = EntityData::Alias(AliasData {
            attributes,
            visibility,
            parameters: parameters
                .into_iter()
                .map(|parameter| parameter.data)
                .collect(),
            ty: Some(ty::type_ref(
                decl.ty().ok(),
                self.file,
                &mut self.diagnostics,
            )),
        });

        self.entity(decl.syntax(), position, Some(name), data);
    }

    /// Declares one class and its members ([ADR-0036]).
    ///
    /// A member is a name of the class's namespace, so its identity is the class and the name
    /// it is written under ([ADR-0038]). A body of a member is not read yet: the identity a
    /// body is checked under is not part of the HIR, and the member is read as its declaration.
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    /// [ADR-0038]: ../../docs/adr/0038-identity-interfaces-incrementality.md
    fn class(&mut self, decl: &ClassDecl, position: ItemSyntaxLoc) {
        let attributes = self.attributes(&decl.attributes());
        let visibility = decl::visibility(decl.visibility_token());
        let name = syntax::name(decl.name());
        let parameters = self.type_parameters(decl.parameters());

        self.repeated_type_parameters(&name, &parameters);

        let bound: Vec<Name> = parameters
            .iter()
            .map(|parameter| parameter.data.name.clone())
            .collect();

        let superclasses = decl.superclasses().map_or_else(Vec::new, |list| {
            list.types()
                .syntax()
                .children()
                .filter_map(TypeSyntax::cast)
                .map(|ty| {
                    path::written_names(ty.syntax(), &bound, &mut self.names);
                    ty::type_of(ty, self.file, &mut self.diagnostics)
                })
                .collect()
        });

        let mut members = Vec::new();
        let mut member_bodies = Vec::new();
        let mut seen = Vec::new();
        let mut required = None;
        let mut required_written = false;

        let list = decl.members();

        for node in list.syntax().children() {
            let Some(member) = ClassMemberSyntax::cast(node) else {
                continue;
            };

            match member {
                ClassMemberSyntax::AssocTypeDecl(assoc) => {
                    let member_name = syntax::name(assoc.name());
                    let disambiguator =
                        self.class_member_name(&name, &member_name, assoc.syntax(), &mut seen);

                    members.push(ClassMemberData {
                        name: member_name,
                        disambiguator,
                        data: ClassMember::Assoc(self.assoc_type(&assoc, &bound)),
                    });
                },
                ClassMemberSyntax::FunDecl(function) => {
                    let member_name = syntax::name(function.name());
                    let disambiguator =
                        self.class_member_name(&name, &member_name, function.syntax(), &mut seen);

                    self.written_function_names(&function, &bound);

                    let data = self.function_data(&function, visibility, &name, &member_name);

                    if function.body().is_some() {
                        member_bodies.push((function.clone(), member_name.clone(), disambiguator));
                    }

                    members.push(ClassMemberData {
                        name: member_name,
                        disambiguator,
                        data: ClassMember::Function(data),
                    });
                },
                ClassMemberSyntax::RequiredDecl(required_decl) => {
                    if required_written {
                        let error = LoweringError::DuplicateRequired {
                            class: name.clone(),
                        };
                        let diagnostic = LoweringDiag::new(
                            error,
                            syntax::span(self.file, required_decl.syntax()),
                        );

                        self.diagnostics.push(diagnostic);
                    }

                    required_written = true;
                    required = required_decl
                        .formula()
                        .ok()
                        .map(|formula| required_formula(&formula));
                },
                ClassMemberSyntax::BogusClassMember(_) => {},
            }
        }

        let data = EntityData::Class(ClassData {
            attributes,
            visibility,
            parameters: parameters
                .into_iter()
                .map(|parameter| parameter.data)
                .collect(),
            superclasses,
            members,
            required,
        });

        let loc = self.entity(decl.syntax(), position, Some(name), data);
        let class = EntityLoc {
            module: loc.module,
            item: mlkc_hir_def::ClassLoc::try_from(loc.item).expect("a class is a class"),
        };

        for (function, member, disambiguator) in member_bodies {
            let member = mlkc_hir_def::MemberLoc::with_disambiguator(
                mlkc_hir_def::MemberOwner::Class(class.clone()),
                member,
                disambiguator,
            );

            self.member_body(&function, member);
        }
    }

    /// Declares one impl and its members, or the entry it is another name for ([ADR-0036]).
    ///
    /// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
    fn implementation(&mut self, decl: &ImplDecl, position: ItemSyntaxLoc) {
        let attributes = self.attributes(&decl.attributes());
        let visibility = decl::visibility(decl.visibility_token());
        let explicit = decl.explicit_token().is_some();
        let name = syntax::name(decl.name());
        let parameters = self.type_parameters(decl.parameters());

        self.repeated_type_parameters(&name, &parameters);

        let bound: Vec<Name> = parameters
            .iter()
            .map(|parameter| parameter.data.name.clone())
            .collect();

        if let Some(list) = decl.constraints() {
            self.written_constraint_names(&list, &bound);
        }

        let constraints = decl
            .constraints()
            .map_or_else(ConstraintListData::default, |list| {
                decl::constraints_of(&list, self.file, &mut self.diagnostics)
            });
        let head = decl.head().ok().map(|head| {
            path::written_names(head.syntax(), &bound, &mut self.names);
            ty::type_ref(Some(head), self.file, &mut self.diagnostics)
        });

        let body = match decl.body() {
            Ok(ImplBodySyntax::ImplMembers(members)) => {
                let mut data = Vec::new();
                let mut member_bodies = Vec::new();
                let mut seen = Vec::new();

                for node in members.members().syntax().children() {
                    let Some(member) = ImplMemberSyntax::cast(node.clone()) else {
                        continue;
                    };

                    match member {
                        ImplMemberSyntax::AssocTypeDecl(assoc) => {
                            let member_name = syntax::name(assoc.name());
                            let disambiguator = self.impl_member_name(
                                &name,
                                &member_name,
                                assoc.syntax(),
                                &mut seen,
                            );
                            let assoc = self.assoc_type(&assoc, &bound);

                            if assoc.ty.is_none() {
                                let error = LoweringError::ImplAssocWithoutEquation {
                                    implementation: name.clone(),
                                    member: member_name.clone(),
                                };
                                let diagnostic =
                                    LoweringDiag::new(error, syntax::span(self.file, &node));

                                self.diagnostics.push(diagnostic);
                            }

                            data.push(ImplMemberData {
                                name: member_name,
                                disambiguator,
                                data: ImplMember::Assoc(assoc),
                            });
                        },
                        ImplMemberSyntax::FunDecl(function) => {
                            let member_name = syntax::name(function.name());
                            let disambiguator = self.impl_member_name(
                                &name,
                                &member_name,
                                function.syntax(),
                                &mut seen,
                            );

                            if function.body().is_none() {
                                let error = LoweringError::ImplMemberWithoutBody {
                                    implementation: name.clone(),
                                    member: member_name.clone(),
                                };
                                let diagnostic = LoweringDiag::new(
                                    error,
                                    syntax::span(self.file, function.syntax()),
                                );

                                self.diagnostics.push(diagnostic);
                            }

                            self.written_function_names(&function, &bound);

                            if function.body().is_some() {
                                member_bodies.push((
                                    function.clone(),
                                    member_name.clone(),
                                    disambiguator,
                                ));
                            }

                            let member_data =
                                self.function_data(&function, visibility, &name, &member_name);

                            data.push(ImplMemberData {
                                name: member_name,
                                disambiguator,
                                data: ImplMember::Function(member_data),
                            });
                        },
                        ImplMemberSyntax::BogusImplMember(_) => {},
                    }
                }

                (ImplBodyData::Members(data), member_bodies)
            },
            Ok(ImplBodySyntax::ImplEntry(entry)) => {
                (
                    ImplBodyData::Entry(decl::entry(
                        entry.name(),
                        entry.type_args(),
                        entry.dictionaries(),
                        self.file,
                        &mut self.diagnostics,
                    )),
                    Vec::new(),
                )
            },
            Err(_) => (ImplBodyData::Members(Vec::new()), Vec::new()),
        };

        let (body, member_bodies) = body;

        let data = EntityData::Impl(ImplData {
            attributes,
            visibility,
            explicit,
            derived: false,
            parameters: parameters
                .into_iter()
                .map(|parameter| parameter.data)
                .collect(),
            constraints,
            head,
            body,
        });

        let loc = self.entity(decl.syntax(), position, Some(name), data);
        let implementation = EntityLoc {
            module: loc.module,
            item: mlkc_hir_def::ImplLoc::try_from(loc.item).expect("an impl is an impl"),
        };

        for (function, member, disambiguator) in member_bodies {
            let member = mlkc_hir_def::MemberLoc::with_disambiguator(
                mlkc_hir_def::MemberOwner::Impl(implementation.clone()),
                member,
                disambiguator,
            );

            self.member_body(&function, member);
        }
    }

    /// Lowers an associated type, or the alias the class's namespace gives a type.
    fn assoc_type(&mut self, decl: &AssocTypeDecl, outer_bound: &[Name]) -> AssocData {
        let parameters = self.type_parameters(decl.parameters());
        let mut bound = outer_bound.to_vec();
        bound.extend(
            parameters
                .iter()
                .map(|parameter| parameter.data.name.clone()),
        );

        AssocData {
            parameters: parameters
                .into_iter()
                .map(|parameter| parameter.data)
                .collect(),
            ty: decl.equation().map(|equation| {
                if let Ok(ty) = equation.ty() {
                    path::written_names(ty.syntax(), &bound, &mut self.names);
                }

                ty::type_ref(equation.ty().ok(), self.file, &mut self.diagnostics)
            }),
        }
    }

    /// Lowers a method of a class or of an impl, and reports what a member may not carry.
    fn function_data(
        &mut self,
        decl: &FunDecl,
        visibility: Visibility,
        owner: &Name,
        member: &Name,
    ) -> FunctionData {
        if decl.visibility_token().is_some() {
            let error = LoweringError::MemberVisibility {
                owner: owner.clone(),
                member: member.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, decl.syntax()));

            self.diagnostics.push(diagnostic);
        }

        let parameters = self.type_parameters(decl.type_parameters());
        self.repeated_type_parameters(member, &parameters);

        let mut parameters: Vec<_> = parameters
            .into_iter()
            .map(|parameter| parameter.data)
            .collect();
        let mut signature = decl::signature(decl, self.file, &mut self.diagnostics);
        let mut constraints = decl::constraints(decl, self.file, &mut self.diagnostics);

        decl::impl_arguments(
            decl,
            member,
            &mut signature,
            &mut parameters,
            &mut constraints,
            self.file,
            &mut self.diagnostics,
        );

        FunctionData {
            attributes: self.attributes(&decl.attributes()),
            visibility,
            signature,
            has_body: decl.body().is_some(),
            type_parameters: parameters,
            constraints,
        }
    }

    /// Remembers the body of a member, when the declaration writes one.
    fn member_body(&mut self, decl: &FunDecl, member: mlkc_hir_def::MemberLoc) {
        if decl.body().is_none() {
            return;
        }

        self.bodies.push(BodyDecl {
            owner: BodyEntityLoc {
                module: self.module,
                item: BodyLoc::Member(member),
            },
            decl: decl.clone(),
        });
    }

    /// Lowers the impls a data declaration derives ([ADR-0039]).
    ///
    /// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
    fn derives(&mut self, clause: &DerivingClause, data_visibility: Visibility) -> Vec<DeriveData> {
        clause
            .entries()
            .syntax()
            .children()
            .filter_map(DeriveEntry::cast)
            .map(|entry| {
                let name = syntax::name(entry.name());
                let visibility = match entry.visibility() {
                    None => data_visibility,
                    Some(token) if token.kind() == mlkc_syntax::T![pub] => {
                        if data_visibility.is_public() {
                            Visibility::Public
                        } else {
                            let diagnostic = LoweringDiag::new(
                                LoweringError::DeriveRaisesVisibility {
                                    implementation: name.clone(),
                                },
                                syntax::span(self.file, entry.syntax()),
                            );
                            self.diagnostics.push(diagnostic);

                            Visibility::Private
                        }
                    },
                    Some(_) => Visibility::Private,
                };
                let class = ty::type_ref(entry.class().ok(), self.file, &mut self.diagnostics);
                let constraints = entry
                    .constraints()
                    .map_or_else(ConstraintListData::default, |list| {
                        decl::constraints_of(&list, self.file, &mut self.diagnostics)
                    });

                DeriveData {
                    visibility,
                    name,
                    class,
                    constraints,
                }
            })
            .collect()
    }

    /// The name of a member of a class, and which member of that name it is.
    fn class_member_name(
        &mut self,
        class: &Name,
        member: &Name,
        node: &SyntaxNode,
        seen: &mut Vec<Name>,
    ) -> u32 {
        let disambiguator = seen.iter().filter(|seen| *seen == member).count() as u32;

        if disambiguator > 0 {
            let error = LoweringError::DuplicateClassMember {
                class: class.clone(),
                name: member.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, node));

            self.diagnostics.push(diagnostic);
        }

        seen.push(member.clone());
        disambiguator
    }

    /// The name of a member of an impl, and which member of that name it is.
    fn impl_member_name(
        &mut self,
        implementation: &Name,
        member: &Name,
        node: &SyntaxNode,
        seen: &mut Vec<Name>,
    ) -> u32 {
        let disambiguator = seen.iter().filter(|seen| *seen == member).count() as u32;

        if disambiguator > 0 {
            let error = LoweringError::DuplicateImplMember {
                implementation: implementation.clone(),
                name: member.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, node));

            self.diagnostics.push(diagnostic);
        }

        seen.push(member.clone());
        disambiguator
    }

    /// Reports a type parameter name another parameter of the same declaration is written with.
    fn repeated_type_parameters(
        &mut self,
        declaration: &Name,
        parameters: &[LoweredTypeParameter],
    ) {
        let mut seen: Vec<Name> = Vec::new();

        for parameter in parameters {
            if !seen.contains(&parameter.data.name) {
                seen.push(parameter.data.name.clone());
                continue;
            }

            let error = LoweringError::DuplicateTypeParameter {
                declaration: declaration.clone(),
                name: parameter.data.name.clone(),
            };
            let diagnostic = LoweringDiag::new(error, parameter.name_span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Lowers the parameters a declaration takes, in the order they are written.
    fn type_parameters(&mut self, parameters: Option<TypeParameters>) -> Vec<LoweredTypeParameter> {
        let Some(parameters) = parameters else {
            return Vec::new();
        };

        parameters
            .parameters()
            .iter()
            .filter_map(|parameter| parameter.ok())
            .map(|parameter| {
                let name = syntax::name(parameter.name());
                let kind = parameter
                    .kind()
                    .and_then(|annotation| annotation.kind().ok())
                    .map_or(Kind::Type, |kind| {
                        crate::ty::kind_of(&kind, &name, self.file, &mut self.diagnostics)
                    });

                LoweredTypeParameter {
                    data: TypeParameterData { name, kind },
                    name_span: self.name_span(parameter.name(), parameter.syntax()),
                }
            })
            .collect()
    }

    /// Reports a parameter name another parameter of the same alias is written with.
    fn repeated_alias_parameters(&mut self, alias: &Name, parameters: &[LoweredTypeParameter]) {
        let mut seen: Vec<Name> = Vec::new();

        for parameter in parameters {
            if !seen.contains(&parameter.data.name) {
                seen.push(parameter.data.name.clone());
                continue;
            }

            let error = LoweringError::DuplicateAliasParameter {
                alias: alias.clone(),
                name: parameter.data.name.clone(),
            };
            let diagnostic = LoweringDiag::new(error, parameter.name_span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Reports a parameter name another parameter of the same data type is written with.
    fn repeated_data_parameters(&mut self, data: &Name, parameters: &[LoweredTypeParameter]) {
        let mut seen: Vec<Name> = Vec::new();

        for parameter in parameters {
            if !seen.contains(&parameter.data.name) {
                seen.push(parameter.data.name.clone());
                continue;
            }

            let error = LoweringError::DuplicateDataParameter {
                data: data.clone(),
                name: parameter.data.name.clone(),
            };
            let diagnostic = LoweringDiag::new(error, parameter.name_span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Lowers one constructor of a data type.
    fn adt_constructor(
        &mut self,
        constructor: &ConstructorSyntax,
        data_visibility: Visibility,
    ) -> LoweredConstructor {
        let name = syntax::name(constructor.name());
        let visibility = if constructor.visibility_token().is_some() {
            Visibility::Private
        } else {
            data_visibility
        };
        let fields = constructor
            .fields()
            .map_or_else(Vec::new, |fields| self.adt_fields(&fields));

        LoweredConstructor {
            name,
            name_span: self.name_span(constructor.name(), constructor.syntax()),
            visibility,
            fields,
        }
    }

    /// Lowers the fields of a data type or of a constructor.
    fn adt_fields(&mut self, fields: &AdtFields) -> Vec<LoweredField> {
        fields
            .fields()
            .iter()
            .filter_map(|field| field.ok())
            .map(|field| {
                let (label, ty, node, positional) = match &field {
                    AdtField::NamedField(named) => {
                        (
                            Some(syntax::name(named.name())),
                            named.ty().ok(),
                            named.syntax().clone(),
                            false,
                        )
                    },
                    AdtField::PositionalField(positional) => {
                        (
                            None,
                            positional.ty().ok(),
                            positional.syntax().clone(),
                            true,
                        )
                    },
                };

                LoweredField {
                    data: FieldData {
                        label,
                        ty: ty::type_ref(ty, self.file, &mut self.diagnostics),
                    },
                    span: syntax::span(self.file, &node),
                    positional,
                }
            })
            .collect()
    }

    /// The span a name is written at, or the declaration it is read from when it is missing.
    fn name_span(
        &self,
        name: mlkc_rowan::SyntaxResult<mlkc_syntax::Name>,
        fallback: &SyntaxNode,
    ) -> Span {
        match name.ok() {
            Some(name) => syntax::span(self.file, name.syntax()),
            None => syntax::span(self.file, fallback),
        }
    }

    /// Reports a constructor name another constructor of the same type is written with.
    fn repeated_constructor_names(&mut self, data: &Name, constructors: &[LoweredConstructor]) {
        let mut seen: Vec<Name> = Vec::new();

        for constructor in constructors {
            if !seen.contains(&constructor.name) {
                seen.push(constructor.name.clone());
                continue;
            }

            let error = LoweringError::DuplicateConstructorName {
                data: data.clone(),
                name: constructor.name.clone(),
            };
            let diagnostic = LoweringDiag::new(error, constructor.name_span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Reports a constructor whose name does not begin with an uppercase letter.
    fn cased_constructors(&mut self, data: &Name, constructors: &[LoweredConstructor]) {
        for constructor in constructors {
            if is_cased(&constructor.name) {
                continue;
            }

            let error = LoweringError::ConstructorNotCased {
                data: data.clone(),
                name: constructor.name.clone(),
            };
            let diagnostic = LoweringDiag::new(error, constructor.name_span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Reports a header that repeats a label or writes a field positionally.
    fn header_fields(&mut self, data: &Name, header: &[LoweredField]) {
        let mut seen: Vec<Name> = Vec::new();

        for field in header {
            if field.positional {
                let error = LoweringError::PositionalFieldWithoutAName {
                    data: data.clone(),
                    constructor: None,
                };
                let diagnostic = LoweringDiag::new(error, field.span);

                self.diagnostics.push(diagnostic);
                continue;
            }

            let Some(label) = &field.data.label else {
                continue;
            };

            if !seen.contains(label) {
                seen.push(label.clone());
                continue;
            }

            let error = LoweringError::DuplicateFieldLabel {
                data: data.clone(),
                constructor: None,
                name: label.clone(),
            };
            let diagnostic = LoweringDiag::new(error, field.span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Reports what is wrong with the own fields of one constructor: a repeated label, a label
    /// the header declares, and a positional field where the full field list requires names.
    fn constructor_fields(
        &mut self,
        data: &Name,
        constructor: &LoweredConstructor,
        header_labels: &[Name],
        header_is_empty: bool,
    ) {
        let mut seen: Vec<Name> = Vec::new();

        for field in &constructor.fields {
            if let Some(label) = &field.data.label {
                if seen.contains(label) {
                    let error = LoweringError::DuplicateFieldLabel {
                        data: data.clone(),
                        constructor: Some(constructor.name.clone()),
                        name: label.clone(),
                    };
                    let diagnostic = LoweringDiag::new(error, field.span);

                    self.diagnostics.push(diagnostic);
                } else {
                    seen.push(label.clone());
                }

                if header_labels.contains(label) {
                    let error = LoweringError::ConstructorFieldRepeatsHeader {
                        data: data.clone(),
                        constructor: constructor.name.clone(),
                        name: label.clone(),
                    };
                    let diagnostic = LoweringDiag::new(error, field.span);

                    self.diagnostics.push(diagnostic);
                }
            }
        }

        let positional = constructor.fields.iter().any(|field| field.positional);

        if positional && (!header_is_empty || constructor.fields.len() != 1) {
            let error = LoweringError::PositionalFieldWithoutAName {
                data: data.clone(),
                constructor: Some(constructor.name.clone()),
            };
            let diagnostic = LoweringDiag::new(error, constructor.name_span);

            self.diagnostics.push(diagnostic);
        }
    }

    /// Declares what one import brings in, name by name.
    fn import(&mut self, decl: &UseDecl, position: ItemSyntaxLoc) {
        // An import of nothing: a tree the parser could not read is what the parse reported,
        // and there is no name for the import to bring in.
        let Ok(tree) = decl.tree() else {
            return;
        };

        let visibility = decl::visibility(decl.visibility_token());

        self.use_tree(
            &tree,
            None,
            visibility,
            syntax::child_position(&position, tree.syntax()),
        );
    }

    /// Declares what one node of an import tree brings in.
    ///
    /// `prefix` is the path the node is read inside: the path written before the group the node
    /// stands in, or `None` for the tree an import is written as, which writes the whole path
    /// itself.
    fn use_tree(
        &mut self,
        tree: &UseTree,
        prefix: Option<&PlainPath>,
        visibility: Visibility,
        position: ItemSyntaxLoc,
    ) {
        // A path the parser could not read is what the parse reported, and there is no name
        // for the import to bring in.
        let Ok(path) = tree.path() else {
            return;
        };

        self.plain_path(&path);

        let written = path::plain(&path);
        let taken_from = match prefix {
            None => written,
            Some(prefix) => path::appended(prefix, &written),
        };

        // A tree that holds a group brings in nothing itself: what it is written as is the
        // path the names inside it are read inside.
        let Some(group) = tree.group() else {
            let alias = tree.alias().map(|alias| syntax::name(alias.name()));

            self.declare_import(&taken_from, alias, tree.syntax(), position, visibility);
            return;
        };

        let group_position = syntax::child_position(&position, group.syntax());
        let items = group.items().syntax().clone();
        let items_position = syntax::child_position(&group_position, &items);

        for node in items.children() {
            let position = syntax::child_position(&items_position, &node);

            // A name of the group the parser could not read is what the parse reported, and
            // the names around it are read as if it were not there.
            match UseGroupItem::cast(node) {
                Some(UseGroupItem::UseSelf(item)) => {
                    let alias = item.alias().map(|alias| syntax::name(alias.name()));

                    // What `self` names is the path the group is written after, which is the
                    // path the node the group belongs to took its names from.
                    self.declare_import(&taken_from, alias, item.syntax(), position, visibility);
                },
                Some(UseGroupItem::UseTree(tree)) => {
                    self.use_tree(&tree, Some(&taken_from), visibility, position)
                },
                Some(UseGroupItem::BogusUseGroupItem(_)) | None => {},
            }
        }
    }

    /// Declares one name an import brings in.
    ///
    /// The name it brings in is what it is brought in under, and the last name of the path when
    /// it is brought in under none.
    fn declare_import(
        &mut self,
        path: &PlainPath,
        alias: Option<Name>,
        node: &SyntaxNode,
        position: ItemSyntaxLoc,
        visibility: Visibility,
    ) {
        // What an import brings in is the name it is renamed to, and the last segment of
        // the path when it is not renamed: `use a::b::C as D` brings in `D`, and `use a::b::C`
        // brings in `C`.
        let name = alias
            .clone()
            .or_else(|| path.last().cloned())
            .unwrap_or_else(Name::missing);

        let data = EntityData::Use(UseData {
            path: PlainPathId::new(path.clone()),
            alias,
            visibility,
        });

        self.entity(node, position, Some(name), data);
    }

    /// Reads the attributes a declaration writes in front of itself.
    ///
    /// The attributes the language has are the ones the HIR has fields for; a name that
    /// nothing knows is a mistake of the module, and the HIR has nowhere to put it. An
    /// attribute written twice is a mistake as well: what it says is what the first writing
    /// says, and the second one is not needed.
    fn attributes<A: FromAttributes>(&mut self, list: &AttributeList) -> A {
        let mut attributes = A::default();

        for attribute in decl::attributes(list) {
            let name = syntax::name(attribute.name());

            let error = if attributes.contains(&name) {
                LoweringError::RepeatedAttribute { name }
            } else if !attributes.insert(&name) {
                LoweringError::UnknownAttribute { name }
            } else {
                continue;
            };

            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, attribute.syntax()));

            self.diagnostics.push(diagnostic);
        }

        attributes
    }

    /// Reports a path that carries type arguments where a path of the project belongs.
    ///
    /// A path of the project is a path of names, and what the arguments belong to is a type;
    /// the diagnostic points at the first of them rather than at the path, which is right
    /// about everything but its arguments.
    fn plain_path(&mut self, path: &mlkc_syntax::Path) {
        let Some(args) = path::type_args(path) else {
            return;
        };

        let error = LoweringError::PathIsNotPlain {
            path: path::plain(path),
        };
        let diagnostic = LoweringDiag::new(error, syntax::span(self.file, args.syntax()));

        self.diagnostics.push(diagnostic);
    }

    /// Declares one entity of the module.
    fn entity(
        &mut self,
        node: &SyntaxNode,
        position: ItemSyntaxLoc,
        name: Option<Name>,
        data: EntityData,
    ) -> EntityLoc {
        let declared = self.builder.declare(name, data, position);

        // The first declaration of a name in a namespace wins, and the one that lost is what a
        // diagnostic is about: the module declared the same name twice, and which of the two
        // its uses mean is not for a scope to decide. A name a module declares in another
        // namespace is not in the way of this one, and is not what this is about.
        if declared.duplicate {
            let error = LoweringError::DuplicateName {
                item: declared.loc.item.clone(),
            };
            let diagnostic = LoweringDiag::new(error, syntax::span(self.file, node));

            self.diagnostics.push(diagnostic);
        }

        declared.loc
    }
}

/// The head of a derived impl: the class the clause names, applied to the data at its own
/// parameters, `Eq[Box[a]]` for a data `Box[a]` ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
fn derive_head(class: &TypeRef, data: &Name, parameters: &[TypeParameterData]) -> TypeRef {
    let data_app = TypeRef::Path(PathData {
        root: PathRoot::Named(data.clone()),
        root_args: parameters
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
    });

    let TypeRef::Path(mut path) = class.clone() else {
        return TypeRef::Missing;
    };

    match path.segments.last_mut() {
        Some(segment) => segment.args.push(data_app),
        None => path.root_args.push(data_app),
    }

    TypeRef::Path(path)
}

#[cfg(test)]
mod tests {
    use mlkc_diagnostics::{Category, DiagKind, Level};
    use mlkc_hir_def::{
        AdtLoc, FunctionLoc, ItemLoc, ItemLocLike, ItemTree, ModuleId, Namespace, PathAnchor,
        PlainPath, TypeRef,
    };
    use mlkc_vfs::{FileId, RelPathBuf};

    use super::{
        EntityData, EntityLoc, LoweredModule, LoweringDiag, LoweringError, ModuleRoot, Name,
        Prelude, ProjectId,
    };

    /// A module that is wrong in the ways the surface of a module can be wrong on its own.
    const SOURCE: &str = "\
#[extern]
data Handle

#[extern]
fun open(handle: Handle): Int =
    1

use std::core::Handle

use std::core::Int

use std::core::Int

#[builtin]
fun max(left: Int, right: Int): Int =
    left

#[builtin]
#[builtin]
data Point

pub fun size(value) =
    value

fun same(left: Int, left: Int): Int =
    left
";

    fn module() -> ModuleId {
        ModuleId(FileId::from_raw(0))
    }

    fn lower(source: &str) -> LoweredModule {
        lower_with(source, &Prelude::none())
    }

    /// The lowering of a module that is given `prelude`.
    fn lower_with(source: &str, prelude: &Prelude) -> LoweredModule {
        let parsed = mlkc_parser::parse(source);
        let root = parsed.tree::<ModuleRoot>();

        crate::lower_module(
            module(),
            &root,
            prelude,
            &[],
            relative("main.mlk").as_path(),
        )
    }

    /// The lowering of a module that may name the projects `projects`.
    fn lower_projects(source: &str, projects: &[ProjectId]) -> LoweredModule {
        let parsed = mlkc_parser::parse(source);
        let root = parsed.tree::<ModuleRoot>();

        crate::lower_module(
            module(),
            &root,
            &Prelude::none(),
            projects,
            relative("main.mlk").as_path(),
        )
    }

    /// The lowering of a module whose file stands at `place`.
    fn lower_at(source: &str, place: &str) -> LoweredModule {
        let parsed = mlkc_parser::parse(source);
        let root = parsed.tree::<ModuleRoot>();

        crate::lower_module(
            module(),
            &root,
            &Prelude::none(),
            &[],
            relative(place).as_path(),
        )
    }

    /// The path of a file, as the lowering is given it: relative to the root of the project the
    /// module is in, or the name of the file alone when it stands in no project.
    fn relative(name: &str) -> RelPathBuf {
        RelPathBuf::try_from(name).expect("a relative path")
    }

    /// The name of the entity a name of the module denotes in `namespace`.
    fn item(tree: &ItemTree, namespace: Namespace, name: &str) -> ItemLoc {
        match tree.scope().anchor(&Name::new(name), namespace) {
            PathAnchor::Item(entity) => entity.item,
            anchor => panic!("`{name}` to be an entity of the module: {anchor:?}"),
        }
    }

    /// The name of the second declaration of a name, which is the one a duplicate is about.
    fn second(tree: &ItemTree, name: &str) -> ItemLoc {
        tree.entities()
            .map(|(loc, _)| loc)
            .find(|loc| loc.name() == Some(&Name::new(name)) && loc.disambiguator() == 1)
            .unwrap_or_else(|| panic!("a second declaration of `{name}`"))
    }

    fn adt(tree: &ItemTree, name: &str) -> AdtLoc {
        AdtLoc::try_from(item(tree, Namespace::Ty, name)).expect("a data type")
    }

    fn function(tree: &ItemTree, name: &str) -> FunctionLoc {
        FunctionLoc::try_from(item(tree, Namespace::Value, name)).expect("a function")
    }

    #[test]
    fn an_impl_argument_becomes_a_hidden_parameter_and_a_binder() {
        let lowered = lower(
            "pub data Int\n\nclass Show[a] =\n    fun show(x: a): Int\nend\n\n\
             fun describe(x: impl Show): Int =\n    x\n",
        );
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let tree = &lowered.item_tree;
        let describe = ItemLoc::Function(function(tree, "describe"));
        let Some(EntityData::Function(data)) = tree.entity_data(describe) else {
            panic!("`describe` to be a function");
        };

        assert_eq!(data.type_parameters.len(), 1);
        assert_eq!(data.type_parameters[0].name.as_str(), "x$impl");
        assert_eq!(data.constraints.binders.len(), 1);
        assert_eq!(data.constraints.binders[0].name, Name::new("x"));

        let Some(TypeRef::Path(hidden)) = &data.signature.params[0].ty else {
            panic!("the parameter to hold the hidden type");
        };
        assert!(matches!(hidden.anchor, PathAnchor::TypeVar(_)));

        let TypeRef::Path(bound) = &data.constraints.binders[0].ty else {
            panic!("the binder to hold the class application");
        };
        assert_eq!(bound.root_args.len(), 1);
    }

    #[test]
    fn a_derive_is_as_visible_as_its_data_unless_it_is_private() {
        let lowered = lower(
            "pub data Int\n\nclass Eq[a] =\n    fun eq(x: a, y: a): Int\nend\n\n\
             pub data Color = Red | Green\n    deriving pub color-eq : Eq\n",
        );
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        let tree = &lowered.item_tree;
        let data = ItemLoc::Adt(adt(tree, "Color"));
        let Some(EntityData::Adt(data)) = tree.entity_data(data) else {
            panic!("`Color` to be a data type");
        };

        assert!(data.derives[0].visibility.is_public());
    }

    #[test]
    fn a_derive_cannot_rise_above_a_private_data_type() {
        let lowered = lower(
            "pub data Int\n\nclass Eq[a] =\n    fun eq(x: a, y: a): Int\nend\n\n\
             data Secret = Secret\n    deriving pub secret-eq : Eq\n",
        );

        assert!(
            lowered.diagnostics.iter().any(|diagnostic| {
                matches!(
                    diagnostic.error(),
                    LoweringError::DeriveRaisesVisibility { .. }
                )
            }),
            "{:?}",
            lowered.diagnostics,
        );
    }

    #[test]
    fn a_module_that_declares_no_path_is_called_by_where_its_file_stands() {
        // A file of a project is a module of it, and the names of the directories the file is
        // under are the names before its own: `lib/arith.mlk` is `project::lib::arith`.
        let lowered = lower_at("fun main(): Unit = 1\n", "lib/arith.mlk");

        assert_eq!(called_by(&lowered), "project::lib::arith");

        // The extension of the file is not a name of the module.
        let lowered = lower_at("fun main(): Unit = 1\n", "arith.mlk");

        assert_eq!(called_by(&lowered), "project::arith");

        // What the module writes is what it is called: a preamble is the path, and the file it
        // is written in is not one when the module declares another.
        let lowered = lower_at(
            "module project::other\n\nfun main(): Unit = 1\n",
            "arith.mlk",
        );

        assert_eq!(called_by(&lowered), "project::other");

        // A file that stands in no project is called by the name of its file. A place that
        // names no file is not a place a module stands at, and the driver keeps a file pushed
        // at one out of the lowering.
        assert_eq!(called_by(&lower("fun main(): Unit = 1\n")), "project::main");
    }

    #[test]
    #[should_panic(expected = "the place of a module to name a file")]
    fn a_place_that_names_no_file_is_not_a_place_a_module_stands_at() {
        lower_at("fun main(): Unit = 1\n", "");
    }

    /// The path a lowered module is called by.
    fn called_by(lowered: &LoweredModule) -> String {
        lowered.item_tree.path().to_string()
    }

    #[test]
    fn the_errors_of_a_module_are_typed_by_what_went_wrong() {
        let lowered = lower(SOURCE);
        let tree = &lowered.item_tree;

        let errors: Vec<&LoweringError> = lowered
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error())
            .collect();

        // The mistakes read in the order the module is written, whatever order the rules were
        // checked in: the two that a whole module decides --- an import of a declared name ---
        // are found last and read where they are.
        assert_eq!(errors, [
            &LoweringError::ExternAdt {
                adt: adt(tree, "Handle"),
            },
            &LoweringError::ExternFunctionHasBody {
                function: function(tree, "open"),
            },
            &LoweringError::ImportOfDeclaredName {
                name: Name::new("Handle"),
                declaration: EntityLoc {
                    module: module(),
                    item: item(tree, Namespace::Ty, "Handle"),
                },
            },
            &LoweringError::DuplicateName {
                item: second(tree, "Int"),
            },
            &LoweringError::BuiltinFunctionHasBody {
                function: function(tree, "max"),
            },
            &LoweringError::RepeatedAttribute {
                name: Name::new("builtin"),
            },
            &LoweringError::PublicParameterWithoutType {
                function: function(tree, "size"),
                parameter: Some(Name::new("value")),
            },
            &LoweringError::PublicFunctionWithoutResult {
                function: function(tree, "size"),
            },
            &LoweringError::DuplicateParameterName {
                function: function(tree, "same"),
                name: Name::new("left"),
            },
        ]);
    }

    #[test]
    fn an_entry_point_is_a_public_function_the_program_writes() {
        let lowered = lower_with(
            "\
#[entry]
#[extern]
pub fun outside(): Unit

#[entry]
fun kept(): Unit =
    1

#[entry]
data NotAFunction
",
            Prelude::standard(),
        );
        let tree = &lowered.item_tree;

        let errors: Vec<&LoweringError> = lowered
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error())
            .collect();

        assert_eq!(errors, [
            &LoweringError::EntryFunctionNotWritten {
                function: function(tree, "outside"),
            },
            &LoweringError::EntryFunctionNotPublic {
                function: function(tree, "kept"),
            },
            &LoweringError::EntryAdt {
                adt: adt(tree, "NotAFunction"),
            },
        ]);
    }

    #[test]
    fn a_name_the_module_knows_nothing_about_is_a_mistake() {
        let lowered = lower("fun main(): Nope = 1\n\nfun both(value: Nope): Nope = value\n");

        let messages: Vec<String> = lowered
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error().message())
            .collect();

        // Every place the name is written is a place a reader is told about.
        assert_eq!(messages, [
            "the name `Nope` is not a name of this module, and names no project",
            "the name `Nope` is not a name of this module, and names no project",
            "the name `Nope` is not a name of this module, and names no project",
        ],);
    }

    #[test]
    fn a_name_of_a_project_is_a_name_the_module_may_name() {
        let lowered = lower_projects(
            "fun read(value: std::core::Int): std::core::Int = value\n",
            &[ProjectId::new("std")],
        );

        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

        // What the root of the path names is the project the module may name, which the
        // lowering resolved as the path was built ([ADR-0016]).
        //
        // [ADR-0016]: ../../docs/adr/0016-inter-module-resolution.md
        let signature = lowered
            .item_tree
            .entities()
            .find_map(|(loc, id)| {
                match lowered.item_tree.entity(id).data() {
                    EntityData::Function(data) if loc.name() == Some(&Name::new("read")) => {
                        Some(&data.signature)
                    },
                    _ => None,
                }
            })
            .expect("the function the module declares");

        let Some(TypeRef::Path(path)) = &signature.params[0].ty else {
            panic!("the parameter to write a type");
        };

        assert_eq!(
            path.anchor,
            PathAnchor::Project(Some(ProjectId::new("std")))
        );
    }

    #[test]
    fn an_error_of_a_kind_has_one_code_and_one_category() {
        let lowered = lower(SOURCE);

        let codes: Vec<&str> = lowered
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error().code())
            .collect();
        assert_eq!(codes, [
            "06", "05", "10", "01", "09", "11", "08", "07", "12"
        ]);

        // The error a host renders is the error, its kind, and where it is: nothing of it is
        // text that a caller has to parse back.
        let diagnostic = lowered.diagnostics[0].to_diagnostic();
        assert_eq!(diagnostic.level, Level::Error);
        assert_eq!(diagnostic.category, Category::Lowering);
        assert_eq!(diagnostic.code, "06");
        assert_eq!(diagnostic.labels.len(), 1);
        assert_eq!(diagnostic.labels[0].span, lowered.diagnostics[0].span());

        // A message is a rendering of the error, and the error is not the message: the text
        // of it says what the facts say and nothing of the kind or the code.
        assert!(
            diagnostic.message.contains("data Handle"),
            "{}",
            diagnostic.message,
        );
    }

    /// The path a name of the module denotes, which is what an import brings in.
    fn import_path(tree: &ItemTree, name: &str, namespace: Namespace) -> String {
        let anchor = tree.scope().anchor(&Name::new(name), namespace);
        let PathAnchor::Use(import) = anchor else {
            panic!("`{name}` to be an import: {anchor:?}");
        };

        match tree.entity_data(ItemLoc::Use(import)) {
            Some(EntityData::Use(data)) => data.path.to_string(),
            other => panic!("the import of `{name}` to be a use: {other:?}"),
        }
    }

    #[test]
    fn the_prelude_brings_its_names_into_the_module() {
        let lowered = lower_with(
            "fun main(): Int = 1\n\nfun unit(): Unit = main()\n",
            Prelude::standard(),
        );
        let tree = &lowered.item_tree;

        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
        // The names the module did not write are imports, and they name what the prelude says.
        assert_eq!(import_path(tree, "Int", Namespace::Ty), "std::prelude::Int");
        assert_eq!(
            import_path(tree, "Unit", Namespace::Ty),
            "std::prelude::Unit"
        );

        // What a signature writes is anchored to them: the type of a function is a path no
        // different from a path of a body.
        let Some(EntityData::Function(main)) =
            tree.entity_data(item(tree, Namespace::Value, "main"))
        else {
            panic!("`main` to be a function");
        };
        let Some(TypeRef::Path(path)) = &main.signature.ret else {
            panic!("`main` to declare the type it returns");
        };
        assert!(matches!(path.anchor, PathAnchor::Use(_)));
    }

    #[test]
    fn a_name_the_module_declares_is_what_it_denotes() {
        let lowered = lower_with("data Int\n\nfun main(): Int = 1\n", Prelude::standard());
        let tree = &lowered.item_tree;

        // The module declares `Int` itself, so the prelude's `Int` is not what the name means.
        assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
        assert_eq!(adt(tree, "Int").name(), Some(&Name::new("Int")));
    }

    #[test]
    fn a_module_that_says_no_prelude_is_given_none() {
        let lowered = lower_with(
            "#[no-prelude]\nmodule project::prelude\n\nfun main(): Int = 1\n",
            Prelude::standard(),
        );
        let tree = &lowered.item_tree;

        assert!(tree.attributes().no_prelude);
        // A name the module did not declare is a name nothing knows: the prelude is not there
        // to answer for it, and the module says so where the name is written.
        assert_eq!(
            tree.scope().anchor(&Name::new("Int"), Namespace::Ty),
            PathAnchor::Unresolved,
        );
        assert_eq!(tree.scope().len(), 1, "`main`, and nothing else");
        assert_eq!(
            lowered
                .diagnostics
                .iter()
                .map(LoweringDiag::error)
                .collect::<Vec<_>>(),
            [&LoweringError::UnresolvedName {
                name: Name::new("Int"),
            }],
        );
    }

    #[test]
    fn the_prelude_of_a_project_replaces_the_one_of_the_language() {
        let prelude = Prelude::from_paths([PlainPath::from_segments([
            Name::new("project"),
            Name::new("core"),
            Name::new("Int"),
        ])]);
        let lowered = lower_with("fun main(): Int = 1\n", &prelude);
        let tree = &lowered.item_tree;

        assert_eq!(
            import_path(tree, "Int", Namespace::Ty),
            "project::core::Int"
        );
        // The prelude replaced the standard one rather than adding to it.
        assert_eq!(
            tree.scope().anchor(&Name::new("Unit"), Namespace::Ty),
            PathAnchor::Unresolved,
        );
    }

    #[test]
    fn a_module_attribute_the_language_has_not_is_a_mistake() {
        let lowered = lower(concat!(
            "#[unknown]\n",
            "#[no-prelude]\n",
            "#[no-prelude]\n",
            "module project::main-module\n",
            "\n",
            "fun main(): Int = 1\n",
        ));

        let errors: Vec<&LoweringError> = lowered
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.error())
            .collect();

        assert_eq!(errors, [
            &LoweringError::UnknownAttribute {
                name: Name::new("unknown"),
            },
            &LoweringError::RepeatedAttribute {
                name: Name::new("no-prelude"),
            },
            // The name of the result of `main`, which no prelude brings in.
            &LoweringError::UnresolvedName {
                name: Name::new("Int"),
            },
        ]);
    }
}
