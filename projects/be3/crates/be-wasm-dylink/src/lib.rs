pub mod names;
#[cfg(test)]
mod tests;

use std::{borrow::Cow, collections::HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const LIBRARY_EXPORT_PREFIX: &str = "__be3_lib_";
pub const LAYOUT_EXPORT_PREFIX: &str = "__be3_dylink_";
/// The custom section of a module linked against libraries that holds its `Plan`, as JSON
/// (`planned`).
pub const PLAN_SECTION: &str = "be3.plan";
pub const LIBRARY_FILE_PREFIX: &str = "lib-";
pub const TABLE: &str = "__indirect_function_table";
pub const STACK_POINTER: &str = "__stack_pointer";
pub const MEMORY_BASE: &str = "__memory_base";
pub const TABLE_BASE: &str = "__table_base";
pub const APPLY_DATA_RELOCS: &str = "__wasm_apply_data_relocs";
pub const CONSTRUCTORS: &str = "__wasm_call_ctors";
pub const PAGE_SIZE: u32 = 65536;
pub const ENV: &str = "env";
pub const GOT_MEMORY: &str = "GOT.mem";
pub const GOT_FUNCTION: &str = "GOT.func";
const MAX_ALIGN_LOG2: u32 = 16;
const IDENTITY_LENGTH: usize = 64;
pub const SHORT_SYMBOL_PREFIX: char = '#';
const SHORTENED: [&str; 3] = ["_R", "_Z", "anon."];
const SHORT_SYMBOL_BYTES: usize = 12;
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn identity(bytes: &[u8]) -> String {
    sha256(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn short_symbol(symbol: &str) -> Cow<'_, str> {
    let short_length = 1 + SHORT_SYMBOL_BYTES * 4 / 3;
    if symbol.len() <= short_length || !SHORTENED.iter().any(|prefix| symbol.starts_with(prefix)) {
        return Cow::Borrowed(symbol);
    }
    let digest = Sha256::digest(symbol.as_bytes());
    let mut short = String::with_capacity(short_length);
    short.push(SHORT_SYMBOL_PREFIX);
    for chunk in digest[..SHORT_SYMBOL_BYTES].chunks(3) {
        let bits = u32::from(chunk[0]) << 16 | u32::from(chunk[1]) << 8 | u32::from(chunk[2]);
        for shift in [18, 12, 6, 0] {
            short.push(char::from(BASE64[(bits >> shift & 63) as usize]));
        }
    }
    Cow::Owned(short)
}

fn is_identity(identity: &str) -> bool {
    identity.len() == IDENTITY_LENGTH
        && identity
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn library_export(position: usize, identity: &str) -> String {
    format!("{LIBRARY_EXPORT_PREFIX}{position}_{identity}")
}

fn libraries<'a>(exports: impl IntoIterator<Item = &'a str>) -> Result<Vec<String>, String> {
    let mut named = Vec::new();
    for export in exports {
        let Some(library) = export.strip_prefix(LIBRARY_EXPORT_PREFIX) else {
            continue;
        };
        let unreadable = || {
            format!(
                "the module names {export:?} as a library it needs, which is not \
                 {LIBRARY_EXPORT_PREFIX}<position>_<SHA-256>"
            )
        };
        let (position, identity) = library.split_once('_').ok_or_else(unreadable)?;
        let position: usize = position.parse().map_err(|_| unreadable())?;
        if !is_identity(identity) {
            return Err(unreadable());
        }
        named.push((position, identity.to_owned()));
    }
    named.sort();
    let positions: Vec<usize> = named.iter().map(|(position, _)| *position).collect();
    if positions
        .iter()
        .enumerate()
        .any(|(at, position)| at != *position)
    {
        return Err(format!(
            "the module numbers its libraries {positions:?}, not from 0 up"
        ));
    }
    Ok(named.into_iter().map(|(_, identity)| identity).collect())
}

pub fn library_file_name(identity: &str) -> String {
    format!("{LIBRARY_FILE_PREFIX}{identity}.wasm")
}

/// The file beside the libraries that lists every name the modules shipped with them import, one
/// to a line (projects/be3/crates/be-tool-package's stage writes it): what the libraries keep among
/// their function and global exports natively (be-wasm-host's `engine::trimmed`), so that every
/// module shipped shares one compile of each. Without it a library keeps what each module that
/// links it imports, and modules importing differently each compile it again.
pub const LIBRARY_IMPORTS: &str = "library-imports.txt";

/// The names the module `bytes` imports.
pub fn imported_names(bytes: &[u8]) -> Result<Vec<String>, String> {
    let invalid =
        |error: wasmparser::BinaryReaderError| format!("the module is not valid: {error}");
    for payload in wasmparser::Parser::new(0).parse_all(bytes) {
        if let wasmparser::Payload::ImportSection(reader) = payload.map_err(invalid)? {
            return reader
                .into_imports()
                .map(|import| import.map(|import| import.name.to_owned()).map_err(invalid))
                .collect();
        }
    }
    Ok(Vec::new())
}

pub fn check_library(bytes: &[u8], identity: &str) -> Result<(), String> {
    let digest = self::identity(bytes);
    if digest == identity {
        Ok(())
    } else {
        Err(format!(
            "its SHA-256 is {digest}, not the {identity} it is named by"
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declared {
    pub memory_size: u32,
    pub memory_align: u32,
    pub table_size: u32,
    pub table_align: u32,
}

impl Declared {
    pub fn export(&self) -> String {
        format!(
            "{LAYOUT_EXPORT_PREFIX}{}_{}_{}_{}",
            self.memory_size, self.memory_align, self.table_size, self.table_align
        )
    }

    pub fn of<'a>(exports: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let layout = exports
            .into_iter()
            .find_map(|export| export.strip_prefix(LAYOUT_EXPORT_PREFIX))
            .ok_or("it does not say how much memory and table it needs")?;
        let unreadable = || format!("its layout {layout} is not one this reads");
        let numbers: Vec<u32> = layout
            .split('_')
            .map(|number| number.parse::<u32>())
            .collect::<Result<_, _>>()
            .map_err(|_| unreadable())?;
        let [memory_size, memory_align, table_size, table_align] = numbers[..] else {
            return Err(unreadable());
        };
        Ok(Self {
            memory_size,
            memory_align: memory_align.min(MAX_ALIGN_LOG2),
            table_size,
            table_align: table_align.min(MAX_ALIGN_LOG2),
        })
    }
}

/// A module as the planner reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Described {
    name: String,
    imports: Vec<(String, String)>,
    functions: HashSet<String>,
    globals: HashSet<String>,
    exports: Vec<String>,
    /// The size of the table it defines.
    table_size: u64,
}

impl Described {
    fn read(bytes: &[u8], name: String) -> Result<Self, String> {
        use wasmparser::{ExternalKind, Payload};
        let invalid =
            |error: wasmparser::BinaryReaderError| format!("{name} is not valid: {error}");
        let mut described = Self::default();
        for payload in wasmparser::Parser::new(0).parse_all(bytes) {
            match payload.map_err(invalid)? {
                Payload::ImportSection(reader) => {
                    for import in reader.into_imports() {
                        let import = import.map_err(invalid)?;
                        described
                            .imports
                            .push((import.module.to_owned(), import.name.to_owned()));
                    }
                }
                Payload::TableSection(reader) => {
                    for table in reader {
                        described.table_size = table.map_err(invalid)?.ty.initial;
                    }
                }
                Payload::ExportSection(reader) => {
                    for export in reader {
                        let export = export.map_err(invalid)?;
                        match export.kind {
                            ExternalKind::Func | ExternalKind::FuncExact | ExternalKind::Tag => {
                                described.functions.insert(export.name.to_owned());
                            }
                            ExternalKind::Global => {
                                described.globals.insert(export.name.to_owned());
                            }
                            ExternalKind::Table | ExternalKind::Memory => {}
                        }
                        described.exports.push(export.name.to_owned());
                    }
                }
                _ => {}
            }
        }
        described.name = name;
        Ok(described)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Import {
    Table,
    StackPointer,
    MemoryBase,
    TableBase,
    Function(usize),
    Address(usize),
    FunctionSlot(i32),
    Elsewhere,
}

/// Where a module goes: its data `memory_base` past the pages the memory grew by for the modules
/// above the root, which lies where it was linked, and its functions from `table_base` of the
/// root's table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub memory_base: u32,
    pub table_base: u32,
    pub imports: Vec<Import>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub slot: u64,
    pub module: usize,
    pub name: String,
}

/// How a module is linked to its libraries, made as it is built (`planned`) and carried out by
/// both loaders: be-wasm-host's `dylink` and be-host's `web/dylink.js`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Its libraries by the SHA-256 of each, the root first, each after the ones it needs.
    pub libraries: Vec<String>,
    /// The pages the memory grows by for every module above the root.
    pub pages: u32,
    /// The size of the root's table, which the rest is placed after.
    pub table_size: u64,
    pub table_grow: u64,
    /// The libraries, then the module itself.
    pub modules: Vec<Placed>,
    pub slots: Vec<Slot>,
}

fn too_big() -> String {
    "the modules ask for more than a 32-bit address space holds".to_owned()
}

fn aligned(value: u64, align: u64) -> u64 {
    value.div_ceil(align.max(1)) * align.max(1)
}

fn declared(modules: &[Described]) -> Result<Vec<Declared>, String> {
    modules
        .iter()
        .skip(1)
        .map(|module| {
            Declared::of(module.exports.iter().map(String::as_str))
                .map_err(|error| format!("{} cannot be linked: {error}", module.name))
        })
        .collect()
}

fn images(declared: &[Declared]) -> (Vec<u64>, u64) {
    let mut next = 0;
    let mut bases = Vec::with_capacity(declared.len());
    for module in declared {
        let base = aligned(next, 1 << module.memory_align);
        bases.push(base);
        next = base + u64::from(module.memory_size);
    }
    (bases, next)
}

fn defined(modules: &[Described], below: usize, has: impl Fn(&Described) -> bool) -> Option<usize> {
    modules[..below].iter().position(has)
}

/// The plan of `modules`, the root and then each after the ones it needs.
fn plan(modules: &[Described], libraries: Vec<String>) -> Result<Plan, String> {
    let table_size = modules
        .first()
        .ok_or("there is no module to link")?
        .table_size;
    let declared = declared(modules)?;
    let (bases, end) = images(&declared);
    let address = |offset: u64| u32::try_from(offset).map_err(|_| too_big());
    let pages = address(end)?.div_ceil(PAGE_SIZE);
    let mut next = table_size;
    let mut table_bases = Vec::with_capacity(declared.len());
    for module in &declared {
        let base = aligned(next, 1 << module.table_align);
        table_bases.push(base);
        next = base + u64::from(module.table_size);
    }
    let mut placed_modules = vec![Placed {
        memory_base: 0,
        table_base: 0,
        imports: Vec::new(),
    }];
    let mut slots = Vec::new();
    for (index, module) in modules.iter().enumerate().skip(1) {
        let memory_base = address(bases[index - 1])?;
        let table_base = u32::try_from(table_bases[index - 1]).map_err(|_| too_big())?;
        let missing = |from: &str, name: &str, what: &str| {
            format!(
                "{} imports {from}.{name}, which {what} exports",
                module.name
            )
        };
        let mut imports = Vec::with_capacity(module.imports.len());
        for (from, name) in &module.imports {
            let (from, name) = (from.as_str(), name.as_str());
            let import = match (from, name) {
                (ENV, TABLE) => Import::Table,
                (ENV, STACK_POINTER) => Import::StackPointer,
                (ENV, MEMORY_BASE) => Import::MemoryBase,
                (ENV, TABLE_BASE) => Import::TableBase,
                (ENV, "memory") => Import::Elsewhere,
                (ENV, _) => Import::Function(
                    defined(modules, index, |module| module.functions.contains(name))
                        .ok_or_else(|| missing(from, name, "no library under it"))?,
                ),
                (GOT_FUNCTION, _) => {
                    let module =
                        defined(modules, index + 1, |module| module.functions.contains(name))
                            .ok_or_else(|| missing(from, name, "nothing it is linked with"))?;
                    slots.push(Slot {
                        slot: next,
                        module,
                        name: name.to_owned(),
                    });
                    next += 1;
                    Import::FunctionSlot((next - 1) as i32)
                }
                (GOT_MEMORY, _) => Import::Address(
                    defined(modules, index + 1, |module| module.globals.contains(name))
                        .ok_or_else(|| missing(from, name, "nothing it is linked with"))?,
                ),
                _ => Import::Elsewhere,
            };
            imports.push(import);
        }
        placed_modules.push(Placed {
            memory_base,
            table_base,
            imports,
        });
    }
    Ok(Plan {
        libraries,
        pages,
        table_size,
        table_grow: next - table_size,
        modules: placed_modules,
        slots,
    })
}

/// The module `bytes` with the plan of its link (`PLAN_SECTION`) against its libraries, which are
/// among `given`.
pub fn planned(bytes: &[u8], given: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let module = Described::read(bytes, "the module".to_owned())?;
    let libraries = libraries(module.exports.iter().map(String::as_str))?;
    let given: Vec<(String, &Vec<u8>)> = given
        .iter()
        .map(|library| (identity(library), library))
        .collect();
    let mut modules = Vec::with_capacity(libraries.len() + 1);
    for library in &libraries {
        let (_, bytes) = given
            .iter()
            .find(|(identity, _)| identity == library)
            .ok_or_else(|| format!("the module needs the library {library}, which is not given"))?;
        modules.push(Described::read(bytes, format!("the library {library}"))?);
    }
    modules.push(module);
    let plan =
        serde_json::to_vec(&plan(&modules, libraries)?).map_err(|error| error.to_string())?;
    let mut planned = bytes.to_vec();
    wasm_encoder::Section::append_to(
        &wasm_encoder::CustomSection {
            name: PLAN_SECTION.into(),
            data: plan.into(),
        },
        &mut planned,
    );
    Ok(planned)
}

impl Plan {
    /// The plan a module holds in its `PLAN_SECTION`.
    pub fn read(section: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(section)
            .map_err(|error| format!("the plan of the module's link does not read: {error}"))
    }

    /// The plan with every module above the root placed in memory, from `at` on.
    pub fn placed(mut self, at: u32) -> Result<Self, String> {
        for module in self.modules.iter_mut().skip(1) {
            module.memory_base = module.memory_base.checked_add(at).ok_or_else(too_big)?;
        }
        Ok(self)
    }

    pub fn address(&self, module: usize, value: i32) -> Result<u32, String> {
        self.modules[module]
            .memory_base
            .checked_add_signed(value)
            .ok_or_else(|| "an address lies past a 32-bit address space".to_owned())
    }
}

/// The memory a module imports, in pages, once `importing_memory` made it import the one it
/// defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportedMemory {
    pub initial: u64,
    pub maximum: Option<u64>,
}

/// A module with the memory it defines imported instead, as `env.memory` of the same
/// type, so that it compiles once and each instance of it is given a memory capped at its own
/// limit (be-wasm-host's and be-wasm-sandbox-host's sandboxes). A module that defines no
/// memory is unchanged. Answers the module and the memory it imports, if any.
pub fn importing_memory(bytes: &[u8]) -> Result<(Vec<u8>, Option<ImportedMemory>), String> {
    use wasm_encoder::Encode;
    use wasmparser::{Parser, Payload};
    let invalid =
        |error: wasmparser::BinaryReaderError| format!("the module is not valid: {error}");
    let (mut defined, mut imported) = (None, None);
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(invalid)? {
            Payload::MemorySection(reader) => {
                for memory in reader {
                    defined = Some(memory.map_err(invalid)?);
                }
            }
            Payload::ImportSection(reader) => {
                for import in reader.into_imports() {
                    if let wasmparser::TypeRef::Memory(memory) = import.map_err(invalid)?.ty {
                        imported = Some(memory);
                    }
                }
            }
            _ => {}
        }
    }
    let pages = |memory: wasmparser::MemoryType| ImportedMemory {
        initial: memory.initial,
        maximum: memory.maximum,
    };
    let Some(memory) = defined else {
        return Ok((bytes.to_vec(), imported.map(pages)));
    };
    let mut import = Vec::new();
    ENV.encode(&mut import);
    MEMORY_NAME.encode(&mut import);
    wasm_encoder::EntityType::Memory(wasm_encoder::MemoryType {
        minimum: memory.initial,
        maximum: memory.maximum,
        memory64: memory.memory64,
        shared: memory.shared,
        page_size_log2: memory.page_size_log2,
    })
    .encode(&mut import);
    let imports = |count: u32, entries: &[u8]| {
        let mut data = Vec::new();
        count.encode(&mut data);
        data.extend_from_slice(entries);
        data.extend_from_slice(&import);
        data
    };
    let mut module = wasm_encoder::Module::new();
    let mut placed = false;
    for payload in Parser::new(0).parse_all(bytes) {
        let payload = payload.map_err(invalid)?;
        let Some((id, range)) = payload.as_section() else {
            continue;
        };
        let section = &bytes[range.start as usize..range.end as usize];
        match &payload {
            Payload::MemorySection(_) => continue,
            Payload::ImportSection(reader) => {
                // The entries follow the count, a LEB128 whose last byte has no high bit.
                let counted = section
                    .iter()
                    .position(|byte| byte & 0x80 == 0)
                    .map_or(section.len(), |last| last + 1);
                let data = imports(reader.count() + 1, &section[counted..]);
                module.section(&wasm_encoder::RawSection { id, data: &data });
                placed = true;
                continue;
            }
            _ => {}
        }
        // A module without imports gets a section for its memory's, before the first known
        // section that follows imports.
        if !placed && id > IMPORT_SECTION {
            let data = imports(1, &[]);
            module.section(&wasm_encoder::RawSection {
                id: IMPORT_SECTION,
                data: &data,
            });
            placed = true;
        }
        module.section(&wasm_encoder::RawSection { id, data: section });
    }
    if !placed {
        let data = imports(1, &[]);
        module.section(&wasm_encoder::RawSection {
            id: IMPORT_SECTION,
            data: &data,
        });
    }
    let imported = ImportedMemory {
        initial: memory.initial,
        maximum: memory.maximum,
    };
    Ok((module.finish(), Some(imported)))
}

const IMPORT_SECTION: u8 = 2;

/// The name a pure guest's memory is imported under, from `ENV`.
pub const MEMORY_NAME: &str = "memory";
