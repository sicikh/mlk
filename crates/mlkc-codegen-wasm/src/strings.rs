//! The functions the compiler writes for its string operations ([ADR-0018], [ADR-0039]).
//!
//! A string is a GC array of bytes, and its length is the array's length ([ADR-0018]).
//! The operations the library declares `#[builtin]` are small functions of the module the
//! compiler emits: an equality, a concatenation, the decimal text of an integer, and the
//! quoted spelling of a string. They are written in the target's own instructions rather than
//! in the language, because the language has no operation over a byte.
//!
//! The functions are planned only when a body of the module uses one, so a module that never
//! touches a string carries neither the type nor the code ([ADR-0008]).
//!
//! [adr-0008]: ../../docs/adr/0008-compiler-driver.md
//! [adr-0018]: ../../docs/adr/0018-values-as-words.md
//! [adr-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md

use mlkc_hir_ty::BuiltinFunction;
use wasm_encoder::{
    AbstractHeapType, BlockType, Function, HeapType, Instruction, RefType, ValType,
};

/// The type of the array a string is, by its index in the module's type section.
///
/// The type is `(array (mut i8))`: mutable, because a function that builds a string writes its
/// bytes after allocating it.
pub(crate) fn array_type() -> wasm_encoder::ArrayType {
    wasm_encoder::ArrayType(wasm_encoder::FieldType {
        element_type: wasm_encoder::StorageType::I8,
        mutable: true,
    })
}

/// The parameters and result of one string function, as the type section declares them.
pub(crate) fn signature(function: BuiltinFunction) -> (Vec<ValType>, ValType) {
    match function {
        BuiltinFunction::StringEq => (vec![eqref(), eqref()], i31()),
        BuiltinFunction::StringAppend => (vec![eqref(), eqref()], eqref()),
        BuiltinFunction::IntToString => (vec![i31()], eqref()),
        BuiltinFunction::StringQuoted => (vec![eqref()], eqref()),
    }
}

/// The body of one string function, over the array type `bytes`.
pub(crate) fn body(function: BuiltinFunction, bytes: u32) -> Function {
    match function {
        BuiltinFunction::StringEq => equality(bytes),
        BuiltinFunction::StringAppend => concatenation(bytes),
        BuiltinFunction::IntToString => decimal(bytes),
        BuiltinFunction::StringQuoted => quoted(bytes),
    }
}

/// A nullable `eqref`, which is what a string crosses the ABI as.
fn eqref() -> ValType {
    ValType::Ref(RefType::EQREF)
}

/// A non-null `(ref i31)`, which is what an integer crosses the ABI as.
fn i31() -> ValType {
    ValType::Ref(RefType::new_abstract(AbstractHeapType::I31, false, false))
}

/// A non-null reference to the byte array of a string.
fn bytes_ref(index: u32) -> RefType {
    RefType {
        nullable: false,
        heap_type: HeapType::Concrete(index),
    }
}

/// A non-null reference to the byte array, as a value type.
fn bytes_val(bytes: u32) -> ValType {
    ValType::Ref(bytes_ref(bytes))
}

/// `ref.cast (ref $bytes)`.
fn cast(bytes: u32) -> Instruction<'static> {
    Instruction::RefCastNonNull(HeapType::Concrete(bytes))
}

/// `array.get_u $bytes`.
fn get(bytes: u32) -> Instruction<'static> {
    Instruction::ArrayGetU(bytes)
}

/// `array.set $bytes`.
fn set(bytes: u32) -> Instruction<'static> {
    Instruction::ArraySet(bytes)
}

/// Pushes a string's length.
fn length(bytes: u32, local: u32) -> [Instruction<'static>; 3] {
    [
        Instruction::LocalGet(local),
        cast(bytes),
        Instruction::ArrayLen,
    ]
}

/// The equality of two strings, by their bytes: `(a, b) -> (ref i31)`.
///
/// The lengths decide first, and the bytes are compared one by one after that. The result is
/// the boxed boolean, which is how a word crosses the ABI ([ADR-0018]).
///
/// [ADR-0018]: ../../docs/adr/0018-values-as-words.md
fn equality(bytes: u32) -> Function {
    // Locals: a's length, b's length, and the index.
    let mut function = Function::new([(3, ValType::I32)]);
    let (len_a, len_b, index) = (2, 3, 4);

    for instruction in length(bytes, 0) {
        function.instruction(&instruction);
    }

    function.instruction(&Instruction::LocalSet(len_a));

    for instruction in length(bytes, 1) {
        function.instruction(&instruction);
    }

    function.instruction(&Instruction::LocalSet(len_b));
    // A string of another length is never equal.
    function.instruction(&Instruction::LocalGet(len_a));
    function.instruction(&Instruction::LocalGet(len_b));
    function.instruction(&Instruction::I32Ne);
    function.instruction(&Instruction::If(BlockType::Empty));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::RefI31);
    function.instruction(&Instruction::Return);
    function.instruction(&Instruction::End);

    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(index));
    function.instruction(&Instruction::Block(BlockType::Empty));

    let done = 1;

    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::LocalGet(len_a));
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::BrIf(done));
    // a[index] != b[index] is not equal.
    function.instruction(&Instruction::LocalGet(0));
    function.instruction(&cast(bytes));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&get(bytes));
    function.instruction(&Instruction::LocalGet(1));
    function.instruction(&cast(bytes));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&get(bytes));
    function.instruction(&Instruction::I32Ne);
    function.instruction(&Instruction::If(BlockType::Empty));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::RefI31);
    function.instruction(&Instruction::Return);
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(index));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::RefI31);
    function.instruction(&Instruction::End);

    function
}

/// One string after another: `(a, b) -> eqref`.
///
/// The result is a fresh array of the sum of the lengths, and the two strings are copied into
/// it.
fn concatenation(bytes: u32) -> Function {
    // Locals: a's length, b's length, and the result.
    let mut function = Function::new([(2, ValType::I32), (1, bytes_val(bytes))]);
    let (len_a, len_b, result) = (2, 3, 4);

    for instruction in length(bytes, 0) {
        function.instruction(&instruction);
    }

    function.instruction(&Instruction::LocalSet(len_a));

    for instruction in length(bytes, 1) {
        function.instruction(&instruction);
    }

    function.instruction(&Instruction::LocalSet(len_b));
    function.instruction(&Instruction::LocalGet(len_a));
    function.instruction(&Instruction::LocalGet(len_b));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::ArrayNewDefault(bytes));
    function.instruction(&Instruction::LocalSet(result));
    // copy(a, result, 0)
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalGet(0));
    function.instruction(&cast(bytes));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalGet(len_a));
    function.instruction(&Instruction::ArrayCopy {
        array_type_index_dst: bytes,
        array_type_index_src: bytes,
    });
    // copy(b, result, len_a)
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(len_a));
    function.instruction(&Instruction::LocalGet(1));
    function.instruction(&cast(bytes));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalGet(len_b));
    function.instruction(&Instruction::ArrayCopy {
        array_type_index_dst: bytes,
        array_type_index_src: bytes,
    });
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::End);

    function
}

/// The decimal text of an integer: `(i31) -> eqref`.
///
/// The number is read out of its box, the sign is written separately, and the digits are
/// written from the end: the last digit of the number is the last byte of the text.
fn decimal(bytes: u32) -> Function {
    // Locals: the value, the sign, the number of digits, the value being counted down, the
    // total length, the digits left to write, the index being written, and the result.
    let mut function = Function::new([(7, ValType::I32), (1, bytes_val(bytes))]);
    let (value, sign, digits, rest, total, left, index, result) = (1, 2, 3, 4, 5, 6, 7, 8);

    function.instruction(&Instruction::LocalGet(0));
    function.instruction(&Instruction::I31GetS);
    function.instruction(&Instruction::LocalSet(value));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(sign));
    // A negative number is written with a minus, and its magnitude is the digits.
    function.instruction(&Instruction::LocalGet(value));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::I32LtS);
    function.instruction(&Instruction::If(BlockType::Empty));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::LocalSet(sign));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalGet(value));
    function.instruction(&Instruction::I32Sub);
    function.instruction(&Instruction::LocalSet(value));
    function.instruction(&Instruction::End);
    // The count of the digits: one, and one more per division by ten that changes the number.
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::LocalSet(digits));
    function.instruction(&Instruction::LocalGet(value));
    function.instruction(&Instruction::LocalSet(rest));
    function.instruction(&Instruction::Block(BlockType::Empty));

    let done = 1;

    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(rest));
    function.instruction(&Instruction::I32Const(10));
    function.instruction(&Instruction::I32LtS);
    function.instruction(&Instruction::BrIf(done));
    function.instruction(&Instruction::LocalGet(rest));
    function.instruction(&Instruction::I32Const(10));
    function.instruction(&Instruction::I32DivS);
    function.instruction(&Instruction::LocalSet(rest));
    function.instruction(&Instruction::LocalGet(digits));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(digits));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    // The text is the digits and, where the number is negative, the sign.
    function.instruction(&Instruction::LocalGet(digits));
    function.instruction(&Instruction::LocalGet(sign));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(total));
    function.instruction(&Instruction::LocalGet(total));
    function.instruction(&Instruction::ArrayNewDefault(bytes));
    function.instruction(&Instruction::LocalSet(result));
    function.instruction(&Instruction::LocalGet(digits));
    function.instruction(&Instruction::LocalSet(left));
    function.instruction(&Instruction::Block(BlockType::Empty));

    let done = 1;

    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(left));
    function.instruction(&Instruction::I32Eqz);
    function.instruction(&Instruction::BrIf(done));
    // index = left - 1 + sign
    function.instruction(&Instruction::LocalGet(left));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Sub);
    function.instruction(&Instruction::LocalGet(sign));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(index));
    // result[index] = '0' + value % 10
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::LocalGet(value));
    function.instruction(&Instruction::I32Const(10));
    function.instruction(&Instruction::I32RemS);
    function.instruction(&Instruction::I32Const(48));
    function.instruction(&Instruction::I32Add);
    function.instruction(&set(bytes));
    // value /= 10; left -= 1
    function.instruction(&Instruction::LocalGet(value));
    function.instruction(&Instruction::I32Const(10));
    function.instruction(&Instruction::I32DivS);
    function.instruction(&Instruction::LocalSet(value));
    function.instruction(&Instruction::LocalGet(left));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Sub);
    function.instruction(&Instruction::LocalSet(left));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    // The sign, where the number is negative.
    function.instruction(&Instruction::LocalGet(sign));
    function.instruction(&Instruction::If(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::I32Const(45));
    function.instruction(&set(bytes));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::End);

    function
}

/// The quoted spelling of a string: `(eqref) -> eqref`.
///
/// The text is wrapped in quotes, and the byte that needs an escape is written as a backslash
/// and its letter. The first pass counts the bytes of the spelling, and the second writes them.
fn quoted(bytes: u32) -> Function {
    // Locals: the length, the index, the length of the spelling, the index of the spelling, the
    // byte, the letter an escape stands for, and the result.
    let mut function = Function::new([(6, ValType::I32), (1, bytes_val(bytes))]);
    let (length_of, index, spelled, written, byte, letter, result) = (1, 2, 3, 4, 5, 6, 7);

    // The length of the spelling: the two quotes, and one or two bytes per byte of the text.
    for instruction in length(bytes, 0) {
        function.instruction(&instruction);
    }

    function.instruction(&Instruction::LocalSet(length_of));
    function.instruction(&Instruction::I32Const(2));
    function.instruction(&Instruction::LocalSet(spelled));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(index));
    function.instruction(&Instruction::Block(BlockType::Empty));

    let done = 1;

    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::LocalGet(length_of));
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::BrIf(done));
    function.instruction(&Instruction::LocalGet(0));
    function.instruction(&cast(bytes));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&get(bytes));
    function.instruction(&Instruction::LocalSet(byte));
    function.instruction(&Instruction::LocalGet(spelled));
    function.instruction(&Instruction::I32Const(2));
    function.instruction(&Instruction::I32Const(1));
    escape_condition(&mut function, byte);
    function.instruction(&Instruction::Select);
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(spelled));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(index));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);

    // The result: the opening quote, the bytes, and the closing quote.
    function.instruction(&Instruction::LocalGet(spelled));
    function.instruction(&Instruction::ArrayNewDefault(bytes));
    function.instruction(&Instruction::LocalSet(result));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(written));
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::I32Const(34));
    function.instruction(&set(bytes));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(written));
    function.instruction(&Instruction::I32Const(0));
    function.instruction(&Instruction::LocalSet(index));
    function.instruction(&Instruction::Block(BlockType::Empty));

    let done = 1;

    function.instruction(&Instruction::Loop(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::LocalGet(length_of));
    function.instruction(&Instruction::I32GeS);
    function.instruction(&Instruction::BrIf(done));
    function.instruction(&Instruction::LocalGet(0));
    function.instruction(&cast(bytes));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&get(bytes));
    function.instruction(&Instruction::LocalSet(byte));
    // The escape, where the byte needs one.
    escape_condition(&mut function, byte);
    function.instruction(&Instruction::If(BlockType::Empty));
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::I32Const(92));
    function.instruction(&set(bytes));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(written));
    escape_letter(&mut function, byte, letter);
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::LocalGet(letter));
    function.instruction(&set(bytes));
    function.instruction(&Instruction::Else);
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::LocalGet(byte));
    function.instruction(&set(bytes));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(written));
    function.instruction(&Instruction::LocalGet(index));
    function.instruction(&Instruction::I32Const(1));
    function.instruction(&Instruction::I32Add);
    function.instruction(&Instruction::LocalSet(index));
    function.instruction(&Instruction::Br(0));
    function.instruction(&Instruction::End);
    function.instruction(&Instruction::End);
    // The closing quote.
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::LocalGet(written));
    function.instruction(&Instruction::I32Const(34));
    function.instruction(&set(bytes));
    function.instruction(&Instruction::LocalGet(result));
    function.instruction(&Instruction::End);

    function
}

/// The bytes the spelling of a string escapes ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
const ESCAPED: [i32; 6] = [
    0,  // `\0`
    9,  // `\t`
    10, // `\n`
    13, // `\r`
    34, // `\"`
    92, // `\\`
];

/// Pushes whether `byte` needs an escape.
fn escape_condition(function: &mut Function, byte: u32) {
    for (index, escaped) in ESCAPED.iter().enumerate() {
        function.instruction(&Instruction::LocalGet(byte));
        function.instruction(&Instruction::I32Const(*escaped));
        function.instruction(&Instruction::I32Eq);

        if index > 0 {
            function.instruction(&Instruction::I32Or);
        }
    }
}

/// Pushes the letter an escaped byte is written with, and sets `letter` to it.
fn escape_letter(function: &mut Function, byte: u32, letter: u32) {
    // The letter is the byte itself for the quote and the backslash, and the letter the
    // language spells the control byte with for the rest.
    for (escaped, spelled) in [(0, 48), (9, 116), (10, 110), (13, 114)] {
        function.instruction(&Instruction::LocalGet(byte));
        function.instruction(&Instruction::I32Const(escaped));
        function.instruction(&Instruction::I32Eq);
        function.instruction(&Instruction::If(BlockType::Empty));
        function.instruction(&Instruction::I32Const(spelled));
        function.instruction(&Instruction::LocalSet(letter));
        function.instruction(&Instruction::Else);
    }

    function.instruction(&Instruction::LocalGet(byte));
    function.instruction(&Instruction::LocalSet(letter));
    function.instruction(&Instruction::End);

    for _ in 0..3 {
        function.instruction(&Instruction::End);
    }
}

#[cfg(test)]
mod tests {
    use mlkc_hir_ty::BuiltinFunction;
    use wasm_encoder::{
        CodeSection, CompositeInnerType, CompositeType, FunctionSection, Module, SubType,
        TypeSection,
    };

    use super::{array_type, body, signature};

    fn validates(function: BuiltinFunction) {
        let (params, ret) = signature(function);
        let mut types = TypeSection::new();
        types.ty().function(params, [ret]);
        types.ty().subtype(&SubType {
            is_final: true,
            supertype_idxs: Vec::new(),
            composite_type: CompositeType {
                inner: CompositeInnerType::Array(array_type()),
                shared: false,
                descriptor: None,
                describes: None,
            },
        });

        let mut functions = FunctionSection::new();
        functions.function(0);

        let mut code = CodeSection::new();
        code.function(&body(function, 1));

        let mut module = Module::new();
        module.section(&types);
        module.section(&functions);
        module.section(&code);
        let bytes = module.finish();

        let mut validator = wasmparser::Validator::new_with_features(
            wasmparser::WasmFeatures::GC
                | wasmparser::WasmFeatures::GC_TYPES
                | wasmparser::WasmFeatures::FUNCTION_REFERENCES
                | wasmparser::WasmFeatures::REFERENCE_TYPES,
        );
        if let Err(error) = validator.validate_all(&bytes) {
            use wasmparser::{Parser, Payload};
            let mut near = String::new();

            for payload in Parser::new(0).parse_all(&bytes) {
                if let Payload::CodeSectionEntry(body) = payload.expect("a payload") {
                    let mut reader = body.get_operators_reader().expect("operators");

                    while !reader.eof() {
                        let offset = reader.original_position() as usize;
                        let operator = reader.read().expect("an operator");

                        if offset <= 0x89 && 0x89 < reader.original_position() as usize {
                            near = format!("{offset:#x}: {operator:?}");
                        }
                    }
                }
            }

            panic!(
                "{function:?}: {error} at {near}\n{}",
                wasmprinter::print_bytes(&bytes).unwrap_or_else(|_| "<unprintable>".to_owned())
            );
        }
    }

    #[test]
    fn every_string_helper_validates() {
        validates(BuiltinFunction::StringEq);
        validates(BuiltinFunction::StringAppend);
        validates(BuiltinFunction::IntToString);
        validates(BuiltinFunction::StringQuoted);
    }
}
