//! The module a back end assembles: its imports, its functions, and the WASM module they become.
//!
//! One MLK module becomes one WASM module ([ADR-0020][adr-0020], [ADR-0021][adr-0021]).
//! [`ModuleMir`] is what `assemble_module` reads: the checked bodies and their MIR, the
//! signatures their owners have, the functions they call and do not declare, and the data types of
//! the language.
//!
//! A function the module does not declare is an import: a function of another module, or one
//! declared `#[extern]` and implemented by the host. Its WASM index comes before every local
//! function, which is what the function index space of a module is, and that is why a layout is
//! a value of its own ([`layout`]): the emitter and the assembler both read it, so a body embeds
//! the same index the assembler numbered the function with.
//!
//! Assembly is deterministic: imports keep the order the module lists them in, functions the
//! order the module declares them, and two compilations of one module agree byte for byte.
//!
//! [adr-0020]: ../../docs/adr/0020-wasm-backend.md
//! [adr-0021]: ../../docs/adr/0021-translation-units.md

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use mlkc_hir_def::{
    AdtLoc, AdtRef, BodyEntityLoc, ClassLoc, EntityLoc, FunctionLoc, LocalAdtId, Name,
};
use mlkc_hir_ty::{BuiltinFunction, Builtins, DataTypes, Ty};
use mlkc_lir_wasm::Body as LirBody;
use mlkc_mir::{Body as MirBody, CodeRef, FunctionLoc as MirFunctionLoc, Rvalue, StmtKind};
use wasm_encoder::{
    ArrayType, CodeSection, CompositeInnerType, CompositeType, ElementSection, Elements,
    EntityType, ExportKind, ExportSection, FieldType, FuncType, FunctionSection, HeapType,
    ImportSection, IndirectNameMap, NameMap, NameSection, RefType, StorageType, StructType,
    SubType, TypeSection, ValType,
};

use crate::{
    dwarf::{self, Sources},
    emit::{CodegenDiag, FuncArtifact, FunctionCtx, emit_function},
    refine::{self, AbiType},
    sourcemap,
};

/// The signature of a body: one parameter per parameter of the owner, and one result.
///
/// The types are the checker's, and the WASM signature is the shape they give ([`FnShape`]):
/// an immediate crosses as an `(ref i31)` and every other type as a word, `eqref`
/// ([ADR-0018][adr-0018]).
///
/// [adr-0018]: ../../docs/adr/0018-values-as-words.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnSignature {
    /// The parameters, in the order the function takes them.
    pub params: Vec<Ty>,
    /// What the function gives back.
    pub ret: Ty,
}

impl FnSignature {
    /// The shape the signature crosses the ABI as ([`FnShape`]).
    pub fn shape(&self, builtins: &Builtins) -> FnShape {
        FnShape {
            params: self
                .params
                .iter()
                .map(|ty| refine::of_ty(ty, builtins).abi())
                .collect(),
            ret: self.ret_shape(builtins),
        }
    }

    /// What the result crosses the ABI as.
    pub fn ret_shape(&self, builtins: &Builtins) -> AbiType {
        refine::of_ty(&self.ret, builtins).abi()
    }
}

/// What a signature crosses the ABI as: what every parameter and the result are ([`AbiType`]).
///
/// An immediate is an `(ref i31)`, which a value of an immediate type already is, and every
/// other type is a word, an `eqref` ([ADR-0018][adr-0018]). Two signatures of one shape share
/// a type in the type section of the module.
///
/// [adr-0018]: ../../docs/adr/0018-values-as-words.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnShape {
    /// What every parameter crosses as, in the order the function takes them.
    pub params: Vec<AbiType>,
    /// What the result crosses as.
    pub ret: AbiType,
}

/// The `$fn` and `$closure` types of one shape ([ADR-0026][adr-0026]).
///
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClosureTypes {
    /// The type of the code: `$fn(shape)`, which takes the closure first.
    pub fn_type: u32,
    /// The type of the closure: `$closure(shape)`, a struct whose one field is the code.
    pub closure: u32,
}

/// What the layout knows about one lambda ([ADR-0026][adr-0026]).
///
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosurePlan {
    /// The index of the lifted function in the function index space.
    pub index: u32,
    /// The shapes of its captures, in the order they are stored.
    pub captures: Vec<AbiType>,
    /// The `$fn` and `$closure` types of its shape.
    pub types: ClosureTypes,
    /// The type of its environment, where it captured something.
    pub env: Option<u32>,
}

impl ClosurePlan {
    /// Whether the lambda captured something, and so has an environment of its own.
    pub fn captures(&self) -> bool {
        !self.captures.is_empty()
    }
}

/// How one data type is represented ([ADR-0040][adr-0040]).
///
/// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPlan {
    /// The shape of the representation.
    kind: DataShape,
    /// The ABI of the header fields, in declaration order.
    header: Vec<AbiType>,
    /// The constructors, in declaration order.
    constructors: Vec<ConstructorPlan>,
}

/// The representation of a data type ([ADR-0040][adr-0040]).
///
/// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataShape {
    /// No value exists.
    Empty,
    /// A closed single-constructor type whose one field is the value.
    Erased,
    /// A closed single-constructor type with no fields: a singleton word.
    Singleton,
    /// A closed single-constructor type with several fields: an untagged struct.
    Struct {
        /// The type of the struct in the type section.
        ty: u32,
    },
    /// A tagged type: a base type with the tag and the header fields, and one struct per
    /// constructor.
    Tagged {
        /// The type of the base in the type section.
        base: u32,
    },
}

/// How one constructor of a data type is represented ([ADR-0040][adr-0040]).
///
/// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorPlan {
    /// The representation tag.
    tag: u32,
    /// The struct type of the constructor, where it has one.
    ty: Option<u32>,
    /// The ABI of the full fields, in declaration order.
    fields: Vec<AbiType>,
}

impl ConstructorPlan {
    /// The representation tag.
    pub fn tag(&self) -> u32 {
        self.tag
    }

    /// The struct type of the constructor, where it has one.
    pub fn ty(&self) -> Option<u32> {
        self.ty
    }

    /// The ABI of the full fields, in declaration order.
    pub fn fields(&self) -> &[AbiType] {
        &self.fields
    }
}

/// How one class is represented as a dictionary ([ADR-0040][adr-0040]).
///
/// A dictionary is a heap array of words: its superclass dictionaries first, then its method
/// function values, in class declaration order. The array type is the class's own, so that a
/// dictionary of one class is not a dictionary of another.
///
/// [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictPlan {
    /// The type of the dictionary array, by its index in the module's type section.
    ty: u32,
}

impl DictPlan {
    /// The type of the dictionary array, by its index in the module's type section.
    pub fn ty(&self) -> u32 {
        self.ty
    }
}

impl DataPlan {
    /// Plans the representation of one data type.
    ///
    /// The type indices are allocated in the order the plan is made: a single untagged struct
    /// takes one index, and a tagged type takes a recursion group of a base and one type per
    /// constructor. An erased type, a singleton, and an empty type take none.
    fn of(shape: &DataTypes, builtins: &Builtins, next: &mut u32) -> Self {
        let header: Vec<AbiType> = shape
            .header()
            .iter()
            .map(|field| refine::of_ty(&field.ty, builtins).abi())
            .collect();
        let mut constructors: Vec<ConstructorPlan> = (0..shape.constructors().len())
            .map(|constructor| {
                ConstructorPlan {
                    tag: shape.tag(constructor),
                    ty: None,
                    fields: shape
                        .full_fields(constructor)
                        .map(|field| refine::of_ty(&field.ty, builtins).abi())
                        .collect(),
                }
            })
            .collect();

        if constructors.is_empty() {
            return Self {
                kind: DataShape::Empty,
                header,
                constructors,
            };
        }

        if shape.is_single_constructor_closed() {
            return match constructors[0].fields.len() {
                0 => {
                    Self {
                        kind: DataShape::Singleton,
                        header,
                        constructors,
                    }
                },
                1 => {
                    Self {
                        kind: DataShape::Erased,
                        header,
                        constructors,
                    }
                },
                _ => {
                    let ty = *next;
                    *next += 1;
                    constructors[0].ty = Some(ty);

                    Self {
                        kind: DataShape::Struct { ty },
                        header,
                        constructors,
                    }
                },
            };
        }

        let base = *next;
        *next += 1;

        for constructor in &mut constructors {
            constructor.ty = Some(*next);
            *next += 1;
        }

        Self {
            kind: DataShape::Tagged { base },
            header,
            constructors,
        }
    }

    /// The shape of the representation.
    pub fn shape(&self) -> &DataShape {
        &self.kind
    }

    /// The ABI of the header fields, in declaration order.
    pub fn header(&self) -> &[AbiType] {
        &self.header
    }

    /// The constructors, in declaration order.
    pub fn constructors(&self) -> &[ConstructorPlan] {
        &self.constructors
    }
}

/// The LIR of one function ([ADR-0026][adr-0026]).
///
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweredFunction {
    /// What the function is.
    pub function: MirFunctionLoc,
    /// The name the function is called by: `fib`, `fib::aux`, `fib::<mlkc@lambda-0>`.
    pub name: String,
    /// The LIR of the function.
    pub body: LirBody,
}

/// The LIR of one HIR body: every function it declares, flat.
///
/// The HIR body is the unit of incrementality ([ADR-0003][adr-0003]), so one value holds the
/// body of its entity and every function lifted out of it; nothing after MIR reads the nesting,
/// because there is none.
///
/// [adr-0003]: ../../docs/adr/0003-id-based-ir.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweredFunctions {
    /// The lowered functions, the body of the entity first, as the module numbers them.
    pub functions: Vec<Arc<LoweredFunction>>,
}

/// One function the back end emitted: the artifact and what names it ([ADR-0026][adr-0026]).
///
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmittedFunction {
    /// What the function is.
    pub function: MirFunctionLoc,
    /// The name of the function, for the `name` section, an export, and a stack trace.
    pub name: String,
    /// Whether the module exports it; a lambda is never exported.
    pub exported: bool,
    /// How many parameters the function's declared signature takes.
    pub arity: u32,
    /// The name of every ABI parameter, in order: a lambda is entered with its environment
    /// first, which no name binds.
    pub param_names: Vec<Option<Name>>,
    /// The WASM type of the function: a plain function type for an entity, the `$fn` of its
    /// shape for a lambda.
    pub type_index: u32,
    /// The artifact of its body.
    pub artifact: FuncArtifact,
}

/// A function the module needs and does not declare.
///
/// It is one of another module of the program, which the linker finds by the canonical path of
/// that module, or one declared `#[extern]` anywhere, which the host provides under the same
/// name ([ADR-0021][adr-0021]).
///
/// [adr-0021]: ../../docs/adr/0021-translation-units.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleImport {
    /// The function the import is of; it is what a body of this module calls.
    ///
    /// It is the body of an entity, or the body of a member of a class or of an impl, which
    /// a dictionary of the importing module holds as a function value ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub function: MirFunctionLoc,
    /// The entity a host implements, where the function is declared `#[extern]`.
    pub entity: Option<EntityLoc<FunctionLoc>>,
    /// The canonical path of the module the function belongs to.
    pub module: String,
    /// The name of the function inside its module.
    pub name: String,
    /// What the function takes and gives back.
    pub signature: FnSignature,
    /// Whether the function is declared `#[extern]`.
    ///
    /// An external function is implemented outside the program, so the import is what a host
    /// provides and not a dependency on another module ([ADR-0021]).
    ///
    /// [adr-0021]: ../../docs/adr/0021-translation-units.md
    pub external: bool,
}

/// One function of a module, as the back end reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleFunction {
    /// What the function is: the body of an entity, a function declared in a `local`, or a lambda.
    pub function: MirFunctionLoc,
    /// The name the function is called by: `fib`, `fib::aux`, `fib::<mlkc@lambda-0>`.
    pub name: String,
    /// What the function takes and gives back, without an environment.
    pub signature: FnSignature,
    /// The name of every ABI parameter, in order: a lambda is entered with its environment
    /// first, which no name binds.
    pub param_names: Vec<Option<Name>>,
    /// Whether the module exports it; only a function of an entity is ever exported.
    pub exported: bool,
    /// The SSA body of the function.
    pub body: Arc<MirBody>,
}

/// The key of a data type's shape in a module: one of a module, or one a body declares.
///
/// A local data type is identified by the body that declares it and its id inside that body
/// ([ADR-0035]): an id is a position in the arena of one body, and two bodies number theirs
/// from the start, so the pair is what a module-wide map of shapes needs.
///
/// [ADR-0035]: ../../docs/adr/0035-data-declarations-and-patterns.md
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataKey {
    /// A data type of a module.
    Module(EntityLoc<AdtLoc>),
    /// A data type the given body declares.
    Local(BodyEntityLoc, LocalAdtId),
}

impl DataKey {
    /// The key of `data`, whose local ids belong to `origin`.
    pub fn of(data: &AdtRef, origin: &BodyEntityLoc) -> Self {
        match data {
            AdtRef::Module(adt) => Self::Module(adt.clone()),
            AdtRef::Local(id) => Self::Local(origin.clone(), *id),
        }
    }
}

/// One module: the functions it imports, the ones it declares, and the data types of the language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleMir {
    /// The canonical path of the module, which names it in the `name` section, in an import of
    /// another module, and in a stack trace.
    pub name: String,
    /// The data types of the language, which say what a type refines to.
    pub builtins: Builtins,
    /// The functions the module imports, in the order their indices are assigned.
    pub imports: Vec<ModuleImport>,
    /// Every function the module declares, flat: the bodies of its entities, the functions they
    /// declare in a `local`, and the lambdas they write, in the order the module numbers them.
    pub functions: Vec<ModuleFunction>,
    /// The shapes of the data types the module's code uses, by the data type.
    ///
    /// A data type is here when a constructor, a pattern, or a field read names it; the shape
    /// is what tells the back end how a value of it is represented ([ADR-0040]).
    ///
    /// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    pub datas: BTreeMap<DataKey, DataTypes>,
}

/// Where a string function of the compiler stands in the module ([ADR-0018]).
///
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringHelperPlan {
    /// The index of the function in the function index space.
    function: u32,
    /// The index of its type in the type section.
    ty: u32,
}

impl StringHelperPlan {
    /// The index of the function in the function index space.
    pub fn function(&self) -> u32 {
        self.function
    }

    /// The index of its type in the type section.
    pub fn ty(&self) -> u32 {
        self.ty
    }
}

/// How the functions of a module are numbered in the WASM module it becomes ([ADR-0026]).
///
/// The layout is computed from the module alone, so the emitter and the assembler both derive
/// the same indices, and a function body can embed the index of the function it calls and the
/// index of the lambda a closure wraps. The index space is the one of WASM: the imports first,
/// in the order the module lists them, and then the functions the module declares, flat, in the
/// order the module numbers them.
///
/// The layout also plans the type section: the plain function types, the shape groups
/// `{$fn, $closure}` of every function shape a closure is made of, and the environment type of
/// every capture shape a lambda creates.
///
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
#[derive(Debug, Clone)]
pub struct ModuleLayout {
    builtins: Builtins,
    /// One declared signature per function of the index space, in index order.
    signatures: Vec<FnSignature>,
    /// How many of the signatures are imports; the rest are the module's own functions.
    imports: usize,
    /// The index of every function of the module, that of an import and of a declared function
    /// alike.
    by_function: BTreeMap<MirFunctionLoc, u32>,
    /// The closures:
    closures: BTreeMap<MirFunctionLoc, ClosurePlan>,
    /// The plain function types of the type section, in index order.
    plain: Vec<FnShape>,
    /// The shape groups of the type section, in index order; the group of `shapes[i]` is at
    /// `shape_base() + 2 * i`.
    shapes: Vec<FnShape>,
    /// The environment groups of the type section, in index order; the group of `envs[i]` is at
    /// `env_base() + i`.
    envs: Vec<(FnShape, Vec<AbiType>)>,
    /// The data types the module's code uses, in the order of their keys.
    datas: BTreeMap<DataKey, DataPlan>,
    /// The classes whose dictionaries the module's code builds or reads, in the order of their
    /// entities.
    dicts: BTreeMap<EntityLoc<ClassLoc>, DictPlan>,
    /// The type of a string: a GC array of bytes, at the end of the type section, when the
    /// module's code uses one ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    string: Option<u32>,
    /// The string operations the module's code uses, with where each stands ([ADR-0018]).
    ///
    /// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    helpers: BTreeMap<BuiltinFunction, StringHelperPlan>,
}

impl ModuleLayout {
    /// The data types of the language.
    pub fn builtins(&self) -> &Builtins {
        &self.builtins
    }

    /// The index of a function of the module, if the module declares or imports it.
    pub fn function_index(&self, function: &MirFunctionLoc) -> Option<u32> {
        self.by_function.get(function).copied()
    }

    /// The signature of a function of the module, if the module declares or imports it.
    pub fn signature_of(&self, function: &MirFunctionLoc) -> Option<&FnSignature> {
        let index = self.by_function.get(function)?;

        self.signatures.get(*index as usize)
    }

    /// What the layout knows about a lambda, if the function is one.
    pub fn closure(&self, function: &MirFunctionLoc) -> Option<&ClosurePlan> {
        self.closures.get(function)
    }

    /// The type of a plain function shape, the one a function that is not a lambda uses.
    pub fn plain_type(&self, shape: &FnShape) -> Option<u32> {
        self.plain
            .iter()
            .position(|it| it == shape)
            .map(|at| at as u32)
    }

    /// The `$fn` and `$closure` types of a function shape, where a closure of it exists.
    pub fn closure_types(&self, shape: &FnShape) -> Option<ClosureTypes> {
        let at = self.shapes.iter().position(|it| it == shape)?;

        Some(ClosureTypes {
            fn_type: self.shape_base() + 2 * at as u32,
            closure: self.shape_base() + 2 * at as u32 + 1,
        })
    }

    /// The type of the environment of a capture shape, where one exists.
    pub fn env_type(&self, shape: &FnShape, captures: &[AbiType]) -> Option<u32> {
        let at = self
            .envs
            .iter()
            .position(|(it, fields)| it == shape && fields.as_slice() == captures)?;

        Some(self.env_base() + at as u32)
    }

    /// Whether the concrete type `ty` upcasts to the closure type `closure` without a cast:
    /// the closure type itself, or an environment of it.
    pub fn upcasts(&self, ty: u32, closure: u32) -> bool {
        if ty == closure {
            return true;
        }

        let Some(at) = ty.checked_sub(self.env_base()) else {
            return false;
        };

        self.envs
            .get(at as usize)
            .and_then(|(shape, _)| self.closure_types(shape))
            .is_some_and(|types| types.closure == closure)
    }

    /// The plain function types, in index order.
    pub fn plain_shapes(&self) -> &[FnShape] {
        &self.plain
    }

    /// The shapes whose groups the type section declares, in index order.
    pub fn shape_groups(&self) -> &[FnShape] {
        &self.shapes
    }

    /// The environments whose groups the type section declares, in index order.
    pub fn env_groups(&self) -> &[(FnShape, Vec<AbiType>)] {
        &self.envs
    }

    /// The representation of a data type the module's code uses.
    pub fn data(&self, data: &DataKey) -> Option<&DataPlan> {
        self.datas.get(data)
    }

    /// The data types the type section declares, in index order.
    pub fn data_plans(&self) -> impl ExactSizeIterator<Item = (&DataKey, &DataPlan)> {
        self.datas.iter()
    }

    /// The type of a string, by its index in the type section, when the module's code uses one.
    pub fn string_type(&self) -> Option<u32> {
        self.string
    }

    /// Where a string operation of the compiler stands, if the module's code uses it.
    pub fn string_helper(&self, function: BuiltinFunction) -> Option<&StringHelperPlan> {
        self.helpers.get(&function)
    }

    /// The string operations the module's code uses, in the order they are planned.
    pub fn string_helpers(
        &self,
    ) -> impl ExactSizeIterator<Item = (BuiltinFunction, &StringHelperPlan)> {
        self.helpers
            .iter()
            .map(|(function, plan)| (*function, plan))
    }

    /// The representation of a class's dictionary, if the module's code uses one.
    pub fn dict(&self, class: &EntityLoc<ClassLoc>) -> Option<&DictPlan> {
        self.dicts.get(class)
    }

    /// The dictionaries the type section declares, in index order.
    pub fn dict_plans(&self) -> impl ExactSizeIterator<Item = (&EntityLoc<ClassLoc>, &DictPlan)> {
        self.dicts.iter()
    }

    /// Whether a concrete type of the module is the type `to` or one of its constructor types:
    /// what a value of the type is read as without a cast.
    pub fn data_upcasts(&self, from: u32, to: u32) -> bool {
        if from == to {
            return true;
        }

        self.datas.values().any(|plan| {
            matches!(plan.kind, DataShape::Tagged { base } if base == to)
                && plan.constructors.iter().any(|ctor| ctor.ty == Some(from))
        })
    }

    /// The index the shape groups begin at.
    pub fn shape_base(&self) -> u32 {
        self.plain.len() as u32
    }

    /// The index the environment groups begin at.
    pub fn env_base(&self) -> u32 {
        self.shape_base() + 2 * self.shapes.len() as u32
    }

    /// How many functions of the index space are imports.
    pub fn imported(&self) -> usize {
        self.imports
    }

    /// The number of functions in the index space, imports included.
    pub fn len(&self) -> usize {
        self.signatures.len()
    }

    /// Whether the module imports and declares no function.
    pub fn is_empty(&self) -> bool {
        self.signatures.is_empty()
    }
}

/// Numbers the functions of a module, and plans the types their closures use.
///
/// The functions are the imports, then the entity functions in the order the module numbers them:
/// the body of an entity, the functions it declares in a `local`, and the lambdas it wrote, as the
/// flat set of each HIR body lists them ([ADR-0026]). The types are planned in the order the module
/// meets them: the plain function types, the shape groups of the closure family, and the
/// environments; the shapes and the environments are deduplicated, so two lambdas that capture the
/// same things share one type.
///
/// [adr-0026]: ../../docs/adr/0026-closure-representation.md
pub fn layout(module: &ModuleMir) -> ModuleLayout {
    let builtins = module.builtins.clone();
    let mut planner = Types::default();
    let mut signatures = Vec::with_capacity(module.imports.len() + module.functions.len());
    let mut by_function = BTreeMap::new();
    let mut pending = Vec::new();

    let mut imported_values = Vec::new();

    for import in &module.imports {
        let index = signatures.len() as u32;
        let shape = import.signature.shape(&builtins);

        signatures.push(import.signature.clone());
        planner.plain(&shape);
        // A member body is a dictionary field, so an import of one is a function value the
        // importing module wraps in a closure; the shape is planned for the function and not
        // only for a value of it, so that two modules of a program number it the same way
        // ([ADR-0021], [ADR-0040]). An ordinary import is called directly and needs no
        // closure.
        //
        // [ADR-0021]: ../../docs/adr/0021-translation-units.md
        // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
        if import.function.is_member() {
            planner.shape(&shape);
            imported_values.push((import.function.clone(), index));
        }

        by_function.insert(import.function.clone(), index);
    }

    for function in &module.functions {
        let index = signatures.len() as u32;

        signatures.push(function.signature.clone());
        by_function.insert(function.function.clone(), index);

        // A lambda is a closure: its shape's group is planned, and so is the environment of what
        // it captured. A member body is a closure too, because a dictionary field is a function
        // value and a function reference is not a word ([ADR-0026], [ADR-0040]). Every other
        // function crosses the ABI as its own plain type.
        //
        // [adr-0026]: ../../docs/adr/0026-closure-representation.md
        // [adr-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
        if function.function.is_lambda() || function.function.is_member() {
            let shape = function.signature.shape(&builtins);
            let captures: Vec<AbiType> = function
                .body
                .captures
                .iter()
                .map(|capture| refine::of_ty(&capture.ty, &builtins).abi())
                .collect();
            let at = planner.shape(&shape);
            let env = (!captures.is_empty()).then(|| planner.env(&shape, &captures));

            pending.push((function.function.clone(), PendingClosure {
                index,
                captures,
                at,
                env,
            }));
        } else {
            planner.plain(&function.signature.shape(&builtins));
        }

        // A call through a closure needs the shape's types whether or not a lambda of this
        // module made the closure.
        planner.calls(function.body.code(), &builtins);
    }

    let plain = planner.plain;
    let shapes = planner.shapes;
    let envs = planner.envs;
    let shape_base = plain.len() as u32;
    let env_base = shape_base + 2 * shapes.len() as u32;
    let mut closures = BTreeMap::new();

    // The data types the code uses come after the closure family in the type section, in the
    // order of their entities: the order is a function of the module alone, and two compilations
    // of a module assign the same indices ([ADR-0008], [ADR-0040]).
    //
    // [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    let mut next = env_base + envs.len() as u32;
    let mut datas = BTreeMap::new();

    for data in data_types_of(module) {
        let Some(shape) = module.datas.get(&data) else {
            continue;
        };

        datas.insert(data, DataPlan::of(shape, &builtins, &mut next));
    }

    // The dictionaries come after the data types, in the order of their classes: one array type
    // per class the code builds or reads, for the same reason the data types are ordered by
    // entity ([ADR-0008], [ADR-0040]).
    //
    // [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    let mut dicts = BTreeMap::new();

    for class in dictionary_classes_of(module) {
        let ty = next;
        next += 1;

        dicts.insert(class, DictPlan { ty });
    }

    // A string is a GC array of bytes, and the operations the compiler implements are
    // functions planned after the module's own when the code uses them. A module that never
    // touches a string carries neither the type nor the code ([ADR-0018]).
    //
    // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    let operations = string_helpers_of(module);
    let string = if operations.is_empty() && !uses_string_constants(module) {
        None
    } else {
        let ty = next;
        next += 1;
        Some(ty)
    };
    let mut helpers = BTreeMap::new();

    for (position, helper) in operations.into_iter().enumerate() {
        let ty = next;
        next += 1;
        let function = signatures.len() as u32 + position as u32;

        helpers.insert(helper, StringHelperPlan { function, ty });
    }

    for (function, closure) in pending {
        let types = ClosureTypes {
            fn_type: shape_base + 2 * closure.at as u32,
            closure: shape_base + 2 * closure.at as u32 + 1,
        };

        closures.insert(function, ClosurePlan {
            index: closure.index,
            captures: closure.captures,
            types,
            env: closure.env.map(|env| env_base + env as u32),
        });
    }

    // An imported function a body takes as a value is a closure too, with the code of the
    // import and nothing captured ([ADR-0026]).
    //
    // [ADR-0026]: ../../docs/adr/0026-closure-representation.md
    for (function, index) in imported_values {
        let Some(shape) = signatures
            .get(index as usize)
            .map(|signature| signature.shape(&builtins))
        else {
            continue;
        };
        let Some(at) = shapes.iter().position(|planned| *planned == shape) else {
            continue;
        };
        let types = ClosureTypes {
            fn_type: shape_base + 2 * at as u32,
            closure: shape_base + 2 * at as u32 + 1,
        };

        closures.insert(function, ClosurePlan {
            index,
            captures: Vec::new(),
            types,
            env: None,
        });
    }

    ModuleLayout {
        builtins,
        signatures,
        imports: module.imports.len(),
        by_function,
        closures,
        plain,
        shapes,
        envs,
        datas,
        dicts,
        string,
        helpers,
    }
}

/// Whether the code of the module builds a string constant.
///
/// A string constant is an operation over the string type, so the type is planned for it the
/// way it is planned for a helper ([ADR-0018]).
///
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
fn uses_string_constants(module: &ModuleMir) -> bool {
    module.functions.iter().any(|function| {
        function.body.code().blocks.iter().any(|(_, block)| {
            block.stmts.iter().any(|stmt| {
                matches!(&stmt.kind, mlkc_mir::StmtKind::Assign {
                    rvalue: mlkc_mir::Rvalue::Const(mlkc_mir::Const::Str(_)),
                    ..
                })
            })
        })
    })
}

/// The string operations the module's code uses, in the order the enum declares them.
///
/// The order is a function of the module alone, so two compilations number the same helpers
/// the same way ([ADR-0008]).
///
/// [ADR-0008]: ../../docs/adr/0008-compiler-driver.md
fn string_helpers_of(module: &ModuleMir) -> BTreeSet<BuiltinFunction> {
    let mut helpers = BTreeSet::new();

    for function in &module.functions {
        for (_, block) in function.body.code().blocks.iter() {
            for stmt in &block.stmts {
                let mlkc_mir::StmtKind::Assign {
                    rvalue: mlkc_mir::Rvalue::Prim { op, .. },
                    ..
                } = &stmt.kind
                else {
                    continue;
                };

                match op {
                    mlkc_mir::PrimOp::StringEq => {
                        helpers.insert(BuiltinFunction::StringEq);
                    },
                    mlkc_mir::PrimOp::StringAppend => {
                        helpers.insert(BuiltinFunction::StringAppend);
                    },
                    mlkc_mir::PrimOp::IntToString => {
                        helpers.insert(BuiltinFunction::IntToString);
                    },
                    mlkc_mir::PrimOp::StringQuoted => {
                        helpers.insert(BuiltinFunction::StringQuoted);
                    },
                    _ => {},
                }
            }
        }
    }

    helpers
}

/// The data types the code of a module names.
///
/// A constructor, a pattern, and a field read name a data type; the set is in the order of the
/// entities, which is the order their types take in the type section ([ADR-0040]).
///
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn data_types_of(module: &ModuleMir) -> BTreeSet<DataKey> {
    let mut named = BTreeSet::new();

    for function in &module.functions {
        let origin = function.function.origin();

        for (_, block) in function.body.code().blocks.iter() {
            for stmt in &block.stmts {
                let StmtKind::Assign { rvalue, .. } = &stmt.kind;

                match rvalue {
                    Rvalue::Data { data, .. }
                    | Rvalue::Field { data, .. }
                    | Rvalue::IsConstructor { data, .. } => {
                        named.insert(DataKey::of(data, origin));
                    },
                    _ => {},
                }
            }
        }
    }

    named
}

/// The classes whose dictionaries the code of a module builds or reads.
///
/// A dictionary constructor and a field read name a class; the set is in the order of the
/// entities, which is the order their array types take in the type section ([ADR-0040]).
///
/// [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
fn dictionary_classes_of(module: &ModuleMir) -> BTreeSet<EntityLoc<ClassLoc>> {
    let mut named = BTreeSet::new();

    for function in &module.functions {
        for (_, block) in function.body.code().blocks.iter() {
            for stmt in &block.stmts {
                let StmtKind::Assign { rvalue, .. } = &stmt.kind;

                match rvalue {
                    Rvalue::Dictionary { class, .. } | Rvalue::DictionaryField { class, .. } => {
                        named.insert(class.clone());
                    },
                    Rvalue::Call {
                        callee: mlkc_mir::Callee::Dictionary { class, .. },
                        ..
                    } => {
                        named.insert(class.clone());
                    },
                    _ => {},
                }
            }
        }
    }

    named
}

/// A lambda the layout has to number, before the type indices are known.
struct PendingClosure {
    index: u32,
    captures: Vec<AbiType>,
    at: usize,
    env: Option<usize>,
}

/// The types the module's closures use, interned in the order the module meets them.
#[derive(Default)]
struct Types {
    plain: Vec<FnShape>,
    shapes: Vec<FnShape>,
    envs: Vec<(FnShape, Vec<AbiType>)>,
}

impl Types {
    /// The plain function type of a shape.
    fn plain(&mut self, shape: &FnShape) {
        if !self.plain.contains(shape) {
            self.plain.push(shape.clone());
        }
    }

    /// The shape group of a shape, by its place among the groups.
    fn shape(&mut self, shape: &FnShape) -> usize {
        match self.shapes.iter().position(|it| it == shape) {
            Some(at) => at,
            None => {
                self.shapes.push(shape.clone());

                self.shapes.len() - 1
            },
        }
    }

    /// The environment group of a capture shape, by its place among the groups.
    fn env(&mut self, shape: &FnShape, captures: &[AbiType]) -> usize {
        match self
            .envs
            .iter()
            .position(|(it, fields)| it == shape && fields.as_slice() == captures)
        {
            Some(at) => at,
            None => {
                self.envs.push((shape.clone(), captures.to_vec()));

                self.envs.len() - 1
            },
        }
    }

    /// The shapes of the calls through a closure, and of the calls of a dictionary method, in
    /// one piece of code.
    fn calls(&mut self, code: CodeRef<'_>, builtins: &Builtins) {
        for (_, block) in code.blocks.iter() {
            for stmt in &block.stmts {
                let StmtKind::Assign { rvalue, .. } = &stmt.kind;

                match rvalue {
                    Rvalue::Call {
                        callee: mlkc_mir::Callee::Indirect(operand),
                        ..
                    } => {
                        if let Some(shape) = operand_shape(operand, code, builtins) {
                            self.shape(&shape);
                        }
                    },
                    Rvalue::Call {
                        callee: mlkc_mir::Callee::Dictionary { ty, .. },
                        ..
                    } => {
                        if let Some(shape) = refine::closure_shape_of_ty(ty, builtins) {
                            self.shape(&shape);
                        }
                    },
                    _ => {},
                }
            }
        }
    }
}

/// The ABI shape of the checked type of the operand a closure is called through.
fn operand_shape(
    operand: &mlkc_mir::Operand,
    code: CodeRef<'_>,
    builtins: &Builtins,
) -> Option<FnShape> {
    let mlkc_mir::Operand::Value(value) = operand else {
        return None;
    };

    refine::closure_shape_of_ty(&code.values[*value].ty, builtins)
}

/// What debug information `assemble_module` is asked for ([ADR-0025][adr-0025]).
///
/// A module carries one format and not two: a source map, which is what a browser reads
/// ([`DebugInfo::SourceMap`]), or the tables of DWARF, which is what `lldb` and `gdb` read
/// ([`DebugInfo::DwarfLines`], [`DebugInfo::DwarfFull`]), or none at all
/// ([`DebugInfo::None`]). The option is configuration, which is an input, so the debug
/// information of a module is equal for equal input ([ADR-0008][adr-0008]); the `name` section
/// is written at every option.
///
/// [adr-0008]: ../../docs/adr/0008-compiler-driver.md
/// [adr-0025]: ../../docs/adr/0025-debug-information-formats.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebugInfo {
    /// No debug information: the `name` section alone, which every module carries.
    None,
    /// The source map of a browser: the file, the line, and the column of every instruction,
    /// and the text of every file, carried by the module itself.
    #[default]
    SourceMap,
    /// DWARF line tables, a compile unit, and a subprogram per function.
    DwarfLines,
    /// DWARF line tables, functions, parameters, and locals.
    ///
    /// The DIEs of parameters and locals are a later milestone ([ADR-0025][adr-0025]); until
    /// they are emitted, this option carries what [`DebugInfo::DwarfLines`] carries.
    ///
    /// [adr-0025]: ../../docs/adr/0025-debug-information-formats.md
    DwarfFull,
}

/// One function a module imports: what a linker resolves ([ADR-0021][adr-0021]).
///
/// [adr-0021]: ../../docs/adr/0021-translation-units.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDecl {
    /// The canonical path of the module the function belongs to.
    pub module: String,
    /// The name of the function inside its module.
    pub name: String,
    /// How many words the function takes; it gives back one.
    pub arity: u32,
    /// Whether the function is declared `#[extern]`.
    ///
    /// An external function is implemented outside the program, so the import is what a host
    /// provides and not a dependency on another module ([ADR-0021]): a linker reads this to
    /// know whether to look for a provider among the modules or among its own functions.
    ///
    /// [adr-0021]: ../../docs/adr/0021-translation-units.md
    pub external: bool,
}

/// One function a module offers: what a linker resolves an import to ([ADR-0021][adr-0021]).
///
/// [adr-0021]: ../../docs/adr/0021-translation-units.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportDecl {
    /// The canonical path of the module that offers the function.
    pub module: String,
    /// The name of the function inside its module.
    pub name: String,
    /// How many words the function takes; it gives back one.
    pub arity: u32,
}

/// The WASM module the assembler wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmModule {
    /// The bytes of the module.
    pub bytes: Vec<u8>,
    /// What it needs from other modules and from the host; the linker reads this rather than
    /// parsing what the assembler just wrote.
    pub imports: Vec<ImportDecl>,
    /// What it offers, in the order it offers it; the linker reads this likewise.
    pub exports: Vec<ExportDecl>,
}

/// Compiles every function of a module, and assembles the module they become.
///
/// This is the whole of the back end for one module: one function per entity body, per function
/// declared in a `local`, and per lambda the bodies wrote, in the order the layout numbers them,
/// and [`assemble_module`] over the artifacts. It is what the driver's link stage and a host that
/// shows one module both read.
///
/// `lirs` are the lowered bodies of the module's functions, in declaration order, as the
/// driver pulled them ([ADR-0022][adr-0022]); `sources` are the files the bodies were read
/// from, which the debug information points at ([ADR-0025][adr-0025]).
///
/// # Panics
///
/// Panics when the number of bodies is not the number of functions of the module, which is a
/// mistake of the caller and not of the program.
///
/// [adr-0022]: ../../docs/adr/0022-wasm-lir.md
/// [adr-0025]: ../../docs/adr/0025-debug-information-formats.md
pub fn compile_module(
    module: &ModuleMir,
    lirs: &[Arc<LoweredFunction>],
    debug: DebugInfo,
    sources: &Sources,
) -> (WasmModule, Vec<CodegenDiag>) {
    assert_eq!(
        lirs.len(),
        module.functions.len(),
        "the back end is handed one LIR per function of the module",
    );

    let layout = layout(module);
    let builtins = layout.builtins().clone();
    let mut functions = Vec::with_capacity(module.functions.len());
    let mut diagnostics = Vec::new();

    for (declared, lowered) in module.functions.iter().zip(lirs) {
        emit_one(
            declared,
            lowered,
            &layout,
            &builtins,
            &mut functions,
            &mut diagnostics,
        );
    }

    let (wasm, reports) = assemble_module(module, &functions, debug, sources);

    diagnostics.extend(reports);

    (wasm, diagnostics)
}

/// Emits one function of the module: its body, its name, and the artifact the assembler reads.
fn emit_one(
    function: &ModuleFunction,
    lowered: &LoweredFunction,
    layout: &ModuleLayout,
    builtins: &Builtins,
    functions: &mut Vec<EmittedFunction>,
    diagnostics: &mut Vec<CodegenDiag>,
) {
    assert_eq!(
        function.function, lowered.function,
        "the LIR of a function to be the one the module declares",
    );

    let lambda = layout.closure(&function.function);
    let type_index = match lambda {
        Some(plan) => plan.types.fn_type,
        None => {
            layout
                .plain_type(&function.signature.shape(builtins))
                .expect("every function signature to have a plain function type")
        },
    };

    let ctx = FunctionCtx {
        function: &function.function,
        name: &function.name,
        signature: &function.signature,
        param_names: &function.param_names,
        layout,
        lambda,
    };
    let (artifact, reports) = emit_function(&lowered.body, &ctx);

    diagnostics.extend(reports);
    functions.push(EmittedFunction {
        function: function.function.clone(),
        name: function.name.clone(),
        exported: function.exported,
        arity: function.signature.params.len() as u32,
        param_names: function.param_names.clone(),
        type_index,
        artifact,
    });
}

/// Assembles the WASM module of `module` from the artifacts of its functions.
///
/// `functions` are the artifacts of every function the module declares --- the entity bodies,
/// the functions they declare in a `local`, and the lambdas they wrote --- in the order the
/// layout numbers them; `debug` is the format of debug information the module carries
/// ([`DebugInfo`]).
///
/// # Panics
///
/// Panics when the number of artifacts is not the number of functions of the module, which is
/// a mistake of the caller and not of the program: the driver emits one artifact per body it
/// lowered and nothing else.
pub fn assemble_module(
    module: &ModuleMir,
    functions: &[EmittedFunction],
    debug: DebugInfo,
    sources: &Sources,
) -> (WasmModule, Vec<CodegenDiag>) {
    let layout = layout(module);

    assert_eq!(
        functions.len(),
        layout.len() - layout.imported(),
        "the assembler is handed one artifact per function of the module",
    );

    // Every function of the module has the WASM type its shape gives it: an immediate is a
    // `(ref i31)` and every other type is a word, an `eqref`. One type per shape is all the
    // section needs, and the shapes are interned in the order the module meets them, so an
    // assignment of indices follows from the module alone ([ADR-0021][adr-0021]).
    //
    // The closures of the module add two kinds of types ([ADR-0026][adr-0026]): the shape group
    // of every function shape a closure is made of --- `(rec (type $fn ...) (type $closure
    // (sub (struct (field (ref $fn))))))` --- and the environment of every capture shape a
    // lambda creates, a final subtype of its shape's closure whose fields are the code and the
    // captures. A shape's group and an environment's group each hold exactly their own types:
    // the grouping is part of a type's identity, and an environment inside the shape's group
    // would make the shape differ between two modules that captured differently.
    //
    // [adr-0021]: ../../docs/adr/0021-translation-units.md
    // [adr-0026]: ../../docs/adr/0026-closure-representation.md
    let mut types = TypeSection::new();

    for shape in layout.plain_shapes() {
        types
            .ty()
            .function(shape.params.iter().map(|abi| abi.val_type()), [shape
                .ret
                .val_type()]);
    }

    for (at, shape) in layout.shape_groups().iter().enumerate() {
        let fn_type = layout.shape_base() + 2 * at as u32;

        // `$fn` takes the closure, and `$closure` holds the code ([ADR-0026]): the two
        // references are the group's two types, each to the other.
        //
        // [adr-0026]: ../../docs/adr/0026-closure-representation.md
        let closure_ref = reference(fn_type + 1);
        let function = SubType {
            is_final: true,
            supertype_idxs: Vec::new(),
            composite_type: CompositeType {
                inner: CompositeInnerType::Func(FuncType::new(
                    std::iter::once(closure_ref)
                        .chain(shape.params.iter().map(|abi| abi.val_type())),
                    [shape.ret.val_type()],
                )),
                shared: false,
                descriptor: None,
                describes: None,
            },
        };
        let closure = SubType {
            is_final: false,
            supertype_idxs: Vec::new(),
            composite_type: CompositeType {
                inner: CompositeInnerType::Struct(StructType {
                    fields: vec![FieldType {
                        element_type: StorageType::Val(reference(fn_type)),
                        mutable: false,
                    }]
                    .into(),
                }),
                shared: false,
                descriptor: None,
                describes: None,
            },
        };

        types.ty().rec(vec![function, closure]);
    }

    for (shape, captures) in layout.env_groups() {
        let closure_types = layout
            .closure_types(shape)
            .expect("every environment shape to have a closure");
        let mut fields = Vec::with_capacity(1 + captures.len());

        fields.push(FieldType {
            element_type: StorageType::Val(reference(closure_types.fn_type)),
            mutable: false,
        });

        for capture in captures {
            fields.push(FieldType {
                element_type: StorageType::Val(capture.val_type()),
                mutable: false,
            });
        }

        types.ty().subtype(&SubType {
            is_final: true,
            supertype_idxs: vec![closure_types.closure],
            composite_type: CompositeType {
                inner: CompositeInnerType::Struct(StructType {
                    fields: fields.into(),
                }),
                shared: false,
                descriptor: None,
                describes: None,
            },
        });
    }

    // The data types of the module ([ADR-0040]). An untagged struct is one type. A tagged type
    // is a recursion group: a base type carrying the tag and the header fields, which every
    // constructor type extends with its own fields, so a header field is readable from the base
    // whatever the value's constructor is.
    //
    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    for (_, plan) in layout.data_plans() {
        match plan.shape() {
            DataShape::Empty | DataShape::Erased | DataShape::Singleton => {},
            DataShape::Struct { .. } => {
                let fields = plan.constructors()[0]
                    .fields()
                    .iter()
                    .map(|abi| field_type(*abi))
                    .collect();

                types.ty().subtype(&SubType {
                    is_final: true,
                    supertype_idxs: Vec::new(),
                    composite_type: CompositeType {
                        inner: CompositeInnerType::Struct(StructType { fields }),
                        shared: false,
                        descriptor: None,
                        describes: None,
                    },
                });
            },
            DataShape::Tagged { base } => {
                let base_fields = std::iter::once(field_type(AbiType::Immediate))
                    .chain(plan.header().iter().map(|abi| field_type(*abi)))
                    .collect();
                let base_type = SubType {
                    is_final: false,
                    supertype_idxs: Vec::new(),
                    composite_type: CompositeType {
                        inner: CompositeInnerType::Struct(StructType {
                            fields: base_fields,
                        }),
                        shared: false,
                        descriptor: None,
                        describes: None,
                    },
                };
                let mut group = vec![base_type];

                for constructor in plan.constructors() {
                    let fields = std::iter::once(field_type(AbiType::Immediate))
                        .chain(constructor.fields().iter().map(|abi| field_type(*abi)))
                        .collect();

                    group.push(SubType {
                        is_final: true,
                        supertype_idxs: vec![*base],
                        composite_type: CompositeType {
                            inner: CompositeInnerType::Struct(StructType { fields }),
                            shared: false,
                            descriptor: None,
                            describes: None,
                        },
                    });
                }

                types.ty().rec(group);
            },
        }
    }

    // A dictionary is an array of words: the superclass dictionaries and the method function
    // values, in the order the class declares them ([ADR-0040]). One array type per class keeps
    // the dictionaries of two classes apart, and the index is the one the layout planned.
    //
    // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
    for (..) in layout.dict_plans() {
        types.ty().subtype(&SubType {
            is_final: true,
            supertype_idxs: Vec::new(),
            composite_type: CompositeType {
                inner: CompositeInnerType::Array(ArrayType(field_type(AbiType::Word))),
                shared: false,
                descriptor: None,
                describes: None,
            },
        });
    }

    // A string is a GC array of bytes, and the operations the compiler implements are
    // functions of the module, with their own types ([ADR-0018]). A module that uses no
    // string carries neither the type nor the functions.
    //
    // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    if layout.string_type().is_some() {
        types.ty().subtype(&SubType {
            is_final: true,
            supertype_idxs: Vec::new(),
            composite_type: CompositeType {
                inner: CompositeInnerType::Array(crate::strings::array_type()),
                shared: false,
                descriptor: None,
                describes: None,
            },
        });
    }

    for (function, _) in layout.string_helpers() {
        let (params, ret) = crate::strings::signature(function);

        types.ty().function(params, [ret]);
    }

    let mut import_section = ImportSection::new();
    let mut import_table = Vec::with_capacity(module.imports.len());

    for import in &module.imports {
        let shape = import.signature.shape(&module.builtins);
        // A member body is a dictionary field, so its code is entered with its closure first
        // ([ADR-0026], [ADR-0040]): the module that declares it gives it the type of the shape's
        // closure, and a module that imports it names the same type here.
        //
        // [ADR-0026]: ../../docs/adr/0026-closure-representation.md
        // [ADR-0040]: ../../docs/adr/0040-representation-of-data-and-dictionaries.md
        let type_index = if import.function.is_member() {
            layout
                .closure(&import.function)
                .map(|plan| plan.types.fn_type)
                .expect("an imported member to have a closure plan")
        } else {
            layout
                .plain_type(&shape)
                .expect("an import's shape to be in the type plan")
        };

        import_section.import(
            &import.module,
            &import.name,
            EntityType::Function(type_index),
        );
        import_table.push(ImportDecl {
            module: import.module.clone(),
            name: import.name.clone(),
            arity: import.signature.params.len() as u32,
            external: import.external,
        });
    }

    // The functions the module declares take the indices after the imports; nothing else is
    // numbered in the function index space.
    let offset = module.imports.len() as u32;
    let mut function_section = FunctionSection::new();

    for function in functions {
        function_section.function(function.type_index);
    }

    for (_, plan) in layout.string_helpers() {
        function_section.function(plan.ty());
    }

    let mut exports = ExportSection::new();
    let mut export_table = Vec::new();

    for (index, function) in functions.iter().enumerate() {
        if function.exported {
            let index = offset + index as u32;

            exports.export(&function.name, ExportKind::Func, index);
            export_table.push(ExportDecl {
                module: module.name.clone(),
                name: function.name.clone(),
                arity: function.arity,
            });
        }
    }

    // A function a `ref.func` names must be declared, and a lifted lambda, a member body, and an
    // imported member are only ever named that way: the module declares every one of them in a
    // declarative element segment ([ADR-0026]).
    //
    // [ADR-0026]: ../../docs/adr/0026-closure-representation.md
    let mut declared: Vec<u32> = module
        .imports
        .iter()
        .enumerate()
        .filter(|(_, import)| import.function.is_member())
        .map(|(index, _)| index as u32)
        .collect();
    declared.extend(
        functions
            .iter()
            .enumerate()
            .filter(|(_, function)| function.function.is_lambda() || function.function.is_member())
            .map(|(index, _)| offset + index as u32),
    );

    let mut code = CodeSection::new();

    for function in functions {
        // `CodeSection::raw` writes the size prefix of the entry itself; the artifact holds the
        // body without it, because the layout is what the debug tables measure.
        code.raw(&function.artifact.body);
    }

    // The string helpers follow the bodies of the module: they are code the module owns, not a
    // call into a host, and they carry no source of their own ([ADR-0018]).
    //
    // [ADR-0018]: ../../docs/adr/0018-values-as-words.md
    let helpers: Vec<wasm_encoder::Function> = match layout.string_type() {
        Some(string) => {
            layout
                .string_helpers()
                .map(|(function, _)| crate::strings::body(function, string))
                .collect()
        },
        None => Vec::new(),
    };
    let helper_lengths: Vec<u32> = helpers
        .iter()
        .map(|helper| helper.byte_len() as u32)
        .collect();

    for helper in &helpers {
        code.function(helper);
    }

    let code_layout = dwarf::Layout::of(functions, &helper_lengths);
    let mut wasm = wasm_encoder::Module::new();

    wasm.section(&types);
    wasm.section(&import_section);
    wasm.section(&function_section);
    wasm.section(&exports);

    if !declared.is_empty() {
        let mut elements = ElementSection::new();

        elements.declared(Elements::Functions(Cow::Borrowed(&declared)));
        wasm.section(&elements);
    }

    // A column of the source map is a byte offset in the module ([ADR-0025][adr-0025]), so the
    // offset of the contents of the code section --- after the `id` of the section and its
    // size --- is measured where the module stands when the code section is written. The layout
    // says how long the contents are, and the size is the length of them as an unsigned LEB128.
    //
    // [adr-0025]: ../../docs/adr/0025-debug-information-formats.md
    let code_payload =
        (wasm.as_slice().len() + 1 + dwarf::leb_len(code_layout.payload()) as usize) as u32;

    wasm.section(&code);

    let mut names = NameSection::new();

    names.module(&module.name);

    let mut function_names = NameMap::new();

    for (index, import) in module.imports.iter().enumerate() {
        function_names.append(index as u32, &import.name);
    }

    for (index, function) in functions.iter().enumerate() {
        function_names.append(offset + index as u32, &function.name);
    }

    names.functions(&function_names);

    let mut local_names = IndirectNameMap::new();

    for (index, function) in functions.iter().enumerate() {
        let mut names = NameMap::new();

        // The ABI parameters are locals of every function, and so are the locals the values
        // live in; a name is written for each of them where the source has one. An imported
        // function has no body and no locals of its own.
        for (parameter, name) in function.param_names.iter().enumerate() {
            if let Some(name) = name {
                names.append(parameter as u32, name.as_str());
            }
        }

        for value in &function.artifact.debug {
            let Some(name) = &value.name else {
                continue;
            };

            // A value that is a parameter lives in the local of that parameter, and the loop
            // above named it from the function; the artifact's name for it is the same one.
            if value.local < function.param_names.len() as u32 {
                continue;
            }

            names.append(value.local, name.as_str());
        }

        local_names.append(offset + index as u32, &names);
    }

    names.locals(&local_names);

    wasm.section(&names);

    match debug {
        DebugInfo::None => {},
        DebugInfo::SourceMap => {
            // The map carries the text of every file itself, so a browser needs no host to
            // serve it; the DWARF of a module would be preferred to it by an engine, and the
            // extension that reads DWARF has no sources to show ([`DebugInfo`]).
            if let Some((name, data)) =
                sourcemap::section(functions, sources, &code_layout, code_payload)
            {
                wasm.section(&wasm_encoder::CustomSection {
                    name: name.into(),
                    data: data.into(),
                });
            }
        },
        DebugInfo::DwarfLines | DebugInfo::DwarfFull => {
            for (name, data) in dwarf::sections(module, functions, sources, &code_layout) {
                wasm.section(&wasm_encoder::CustomSection {
                    name: name.into(),
                    data: data.into(),
                });
            }
        },
    }

    (
        WasmModule {
            bytes: wasm.finish(),
            imports: import_table,
            exports: export_table,
        },
        Vec::new(),
    )
}

/// A field of a struct, from what it crosses the ABI as.
fn field_type(abi: AbiType) -> FieldType {
    FieldType {
        element_type: StorageType::Val(abi.val_type()),
        mutable: false,
    }
}

/// A non-nullable reference to a concrete type of the module.
fn reference(ty: u32) -> ValType {
    ValType::Ref(RefType {
        nullable: false,
        heap_type: HeapType::Concrete(ty),
    })
}
