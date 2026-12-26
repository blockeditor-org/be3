//! The relocations of a module's data as data. lld writes `__wasm_apply_data_relocs`, which adds
//! the module's memory or table base to each word of its data that is an address, as an address, an
//! addition and a store of its own for each word: 2 MB of code in the largest library, run once
//! for every instance. V8 took one run of it as reason to optimise it, for seconds of a core in
//! each start. Here the words are listed in a passive segment, and a loop goes through them.

use std::collections::{HashMap, HashSet};

use be_wasm_dylink::{APPLY_DATA_RELOCS, MEMORY_BASE, STACK_POINTER, TABLE_BASE};
use wasm_encoder::{BlockType, Function, Instruction as I, MemArg, RawSection, ValType};
use wasmparser::{DataKind, ExternalKind, FunctionBody, Operator, Parser, Payload, TypeRef};

const CODE: u8 = 10;
const DATA: u8 = 11;
/// How much of the list is in memory at a time, below the stack pointer: nothing else runs
/// meanwhile, and the instance has only started.
const CHUNK: i32 = 4096;
/// Set in a listed word's address, which is a multiple of 4, when the table's base is added to it.
const TABLE: u32 = 1;

const WORD: MemArg = MemArg {
    offset: 0,
    align: 2,
    memory_index: 0,
};

/// The parts of a module this reads and changes.
#[derive(Default)]
struct Module<'a> {
    globals: HashMap<&'a str, u32>,
    functions: u32,
    apply: Option<u32>,
    bodies: Vec<FunctionBody<'a>>,
    segments: Vec<wasmparser::Data<'a>>,
}

impl<'a> Module<'a> {
    fn read(bytes: &'a [u8]) -> wasmparser::Result<Self> {
        let mut module = Self::default();
        for payload in Parser::new(0).parse_all(bytes) {
            match payload? {
                Payload::ImportSection(imports) => {
                    let mut globals = 0;
                    for import in imports.into_imports() {
                        let import = import?;
                        match import.ty {
                            TypeRef::Func(_) | TypeRef::FuncExact(_) => module.functions += 1,
                            TypeRef::Global(_) => {
                                if import.module == be_wasm_dylink::ENV {
                                    module.globals.insert(import.name, globals);
                                }
                                globals += 1;
                            }
                            _ => {}
                        }
                    }
                }
                Payload::ExportSection(exports) => {
                    for export in exports {
                        let export = export?;
                        if export.name == APPLY_DATA_RELOCS && export.kind == ExternalKind::Func {
                            module.apply = Some(export.index);
                        }
                    }
                }
                Payload::CodeSectionEntry(body) => module.bodies.push(body),
                Payload::DataSection(segments) => {
                    module.segments = segments.into_iter().collect::<Result<_, _>>()?;
                }
                _ => {}
            }
        }
        Ok(module)
    }

    /// The word at `address` above the memory base, as the data starts out.
    fn word(&self, memory: u32, address: u32) -> Option<i32> {
        self.segments.iter().find_map(|segment| {
            let DataKind::Active { offset_expr, .. } = &segment.kind else {
                return None;
            };
            let offset: Vec<_> = (offset_expr.get_operators_reader().into_iter())
                .collect::<Result<_, _>>()
                .ok()?;
            // Unoptimised code has a segment for each kind of data, so one may start further on.
            let start = match offset[..] {
                [Operator::GlobalGet { global_index }, Operator::End] if global_index == memory => {
                    0
                }
                [
                    Operator::GlobalGet { global_index },
                    Operator::I32Const { value },
                    Operator::I32Add,
                    Operator::End,
                ] if global_index == memory => value as u32,
                _ => return None,
            };
            let at = address.checked_sub(start)? as usize;
            let word = segment.data.get(at..)?.first_chunk::<4>()?;
            Some(i32::from_le_bytes(*word))
        })
    }
}

/// `bytes` with the words its `__wasm_apply_data_relocs` relocates listed as data where it adds one
/// of the module's bases to what is there already. What it does besides, storing where another
/// module's symbol is, it goes on doing as lld wrote it.
pub fn listed(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let invalid =
        |error: wasmparser::BinaryReaderError| format!("the module is not valid: {error}");
    let module = Module::read(bytes).map_err(invalid)?;
    let base = |name: &str| module.globals.get(name).copied();
    let apply = module.apply.and_then(|at| at.checked_sub(module.functions));
    let Some(apply) = apply else {
        return Ok(bytes.to_vec());
    };
    let (Some(memory), Some(stack)) = (base(MEMORY_BASE), base(STACK_POINTER)) else {
        return Err(format!(
            "{APPLY_DATA_RELOCS} is there, but {MEMORY_BASE} or {STACK_POINTER} is not imported"
        ));
    };
    let (words, rest) = relocated(&module, bytes, apply as usize, memory, base(TABLE_BASE))?;
    if words.is_empty() {
        return Ok(bytes.to_vec());
    }
    let list: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let length = i32::try_from(list.len()).map_err(|_| "the module relocates too many words")?;
    let segment = module.segments.len() as u32;

    let mut code = wasm_encoder::CodeSection::new();
    for (at, body) in module.bodies.iter().enumerate() {
        match at == apply as usize {
            true => {
                let table = base(TABLE_BASE).unwrap_or(memory);
                let bases = Bases {
                    memory,
                    table,
                    stack,
                };
                code.function(&applying(segment, length, &bases, &rest));
            }
            false => {
                code.raw(body.as_bytes());
            }
        }
    }
    let mut data = wasm_encoder::DataSection::new();
    for segment in &module.segments {
        data.raw(&bytes[segment.range.start as usize..segment.range.end as usize]);
    }
    data.passive(list);

    let mut out = wasm_encoder::Module::new();
    for payload in Parser::new(0).parse_all(bytes) {
        let payload = payload.map_err(invalid)?;
        let Some((id, range)) = payload.as_section() else {
            continue;
        };
        match (id, &payload) {
            (_, Payload::DataCountSection { .. }) => {}
            (CODE, _) => {
                // Has to come before the code, which names the list.
                out.section(&wasm_encoder::DataCountSection { count: segment + 1 });
                out.section(&code);
            }
            (DATA, _) => {
                out.section(&data);
            }
            _ => {
                let data = &bytes[range.start as usize..range.end as usize];
                out.section(&RawSection { id, data });
            }
        }
    }
    Ok(out.finish())
}

/// The words the module's function `apply` adds a base to, and the rest of its code: the stores of
/// where another module's symbol is, which only a global says. Refuses any other code: lld writes
/// it otherwise than it did, and passing it on would bring back what this is for.
fn relocated(
    module: &Module<'_>,
    bytes: &[u8],
    apply: usize,
    memory: u32,
    table: Option<u32>,
) -> Result<(Vec<u32>, Vec<u8>), String> {
    let invalid =
        |error: wasmparser::BinaryReaderError| format!("the module is not valid: {error}");
    let unknown = |code: &[Operator<'_>]| {
        format!("{APPLY_DATA_RELOCS} has code in a form be-wasm-link does not know: {code:?}")
    };
    let own = |global: &u32| module.globals.values().any(|own| own == global);
    let mut words = Vec::new();
    let mut listed = HashSet::new();
    let mut rest = Vec::new();
    let mut reader = (module.bodies[apply].get_operators_reader()).map_err(invalid)?;
    // What stores one word: each ends with its store.
    let mut store = Vec::with_capacity(7);
    let mut start = reader.original_position();
    while !reader.eof() {
        store.push(reader.read().map_err(invalid)?);
        let end = reader.original_position();
        if !matches!(store.last(), Some(Operator::I32Store { .. })) {
            continue;
        }
        match store[..] {
            [
                Operator::I32Const { value: address },
                Operator::GlobalGet { global_index: at },
                Operator::I32Add,
                Operator::GlobalGet { global_index: base },
                Operator::I32Const { value },
                Operator::I32Add,
                Operator::I32Store { memarg },
            ] if at == memory
                && (base == memory || Some(base) == table)
                && address % 4 == 0
                && (memarg.offset, memarg.memory) == (0, 0)
                && module.word(memory, address as u32) == Some(value)
                // Its base would be added a second time.
                && listed.insert(address) =>
            {
                words.push(address as u32 | if base == memory { 0 } else { TABLE });
            }
            [
                Operator::I32Const { .. },
                Operator::GlobalGet { global_index: at },
                Operator::I32Add,
                Operator::GlobalGet {
                    global_index: symbol,
                },
                Operator::I32Store { .. },
            ]
            | [
                Operator::I32Const { .. },
                Operator::GlobalGet { global_index: at },
                Operator::I32Add,
                Operator::GlobalGet {
                    global_index: symbol,
                },
                Operator::I32Const { .. },
                Operator::I32Add,
                Operator::I32Store { .. },
            ] if at == memory && !own(&symbol) => {
                rest.extend_from_slice(&bytes[start as usize..end as usize]);
            }
            _ => return Err(unknown(&store)),
        }
        store.clear();
        start = end;
    }
    match store[..] {
        [Operator::End] => Ok((words, rest)),
        _ => Err(unknown(&store)),
    }
}

struct Bases {
    memory: u32,
    table: u32,
    stack: u32,
}

/// `__wasm_apply_data_relocs`, for the list of `length` bytes in `segment` and then `rest`.
fn applying(segment: u32, length: i32, bases: &Bases, rest: &[u8]) -> Function {
    let [scratch, listed, size, at, word, address] = [0, 1, 2, 3, 4, 5];
    let mut function = Function::new([(6, ValType::I32)]);
    let mut all = |instructions: &[I<'_>]| {
        for instruction in instructions {
            function.instruction(instruction);
        }
    };
    all(&[
        I::GlobalGet(bases.stack),
        I::I32Const(CHUNK),
        I::I32Sub,
        I::LocalSet(scratch),
        I::Loop(BlockType::Empty),
        // size = min(length - listed, CHUNK)
        I::I32Const(length),
        I::LocalGet(listed),
        I::I32Sub,
        I::LocalTee(size),
        I::I32Const(CHUNK),
        I::LocalGet(size),
        I::I32Const(CHUNK),
        I::I32LtU,
        I::Select,
        I::LocalSet(size),
        I::LocalGet(scratch),
        I::LocalGet(listed),
        I::LocalGet(size),
        I::MemoryInit {
            mem: 0,
            data_index: segment,
        },
        I::LocalGet(listed),
        I::LocalGet(size),
        I::I32Add,
        I::LocalSet(listed),
        I::LocalGet(scratch),
        I::LocalSet(at),
        I::Loop(BlockType::Empty),
        // address = memory base + the word's, and what is there grows by the word's base
        I::LocalGet(at),
        I::I32Load(WORD),
        I::LocalTee(word),
        I::I32Const(!(TABLE as i32)),
        I::I32And,
        I::GlobalGet(bases.memory),
        I::I32Add,
        I::LocalTee(address),
        I::LocalGet(address),
        I::I32Load(WORD),
        I::GlobalGet(bases.table),
        I::GlobalGet(bases.memory),
        I::LocalGet(word),
        I::I32Const(TABLE as i32),
        I::I32And,
        I::Select,
        I::I32Add,
        I::I32Store(WORD),
        I::LocalGet(at),
        I::I32Const(4),
        I::I32Add,
        I::LocalTee(at),
        I::LocalGet(scratch),
        I::LocalGet(size),
        I::I32Add,
        I::I32LtU,
        I::BrIf(0),
        I::End,
        I::LocalGet(listed),
        I::I32Const(length),
        I::I32LtU,
        I::BrIf(0),
        I::End,
        I::DataDrop(segment),
    ]);
    function.raw(rest.iter().copied());
    function.instruction(&I::End);
    function
}
