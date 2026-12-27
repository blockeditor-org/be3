//! The names of a module's functions, kept compressed in a section of its own (`NAMES_SECTION`) in
//! place of its name section, which V8 holds in memory whole for as long as it holds the module. A
//! release build keeps them so (`package-tools names`); a trap's stack is given its names back as
//! it is reported (`named`), and a profile's module as it is compiled (`unpacked`).

use std::{
    collections::{HashMap, HashSet},
    io::{Read, Write},
};

use wasmparser::{BinaryReader, Name, NameSectionReader, Parser, Payload};

const NAMES_SECTION: &str = "be3.names";

/// `bytes` with its name section compressed.
pub fn packed(bytes: &[u8]) -> Result<Vec<u8>, String> {
    rewritten(bytes, "name", NAMES_SECTION, |names| {
        let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        packer.write_all(names).map_err(|error| error.to_string())?;
        packer.finish().map_err(|error| error.to_string())
    })
}

/// `bytes` as it was before `packed`.
pub fn unpacked(bytes: &[u8]) -> Result<Vec<u8>, String> {
    rewritten(bytes, NAMES_SECTION, "name", unpack)
}

fn unpack(names: &[u8]) -> Result<Vec<u8>, String> {
    let mut unpacked = Vec::new();
    flate2::read::ZlibDecoder::new(names)
        .read_to_end(&mut unpacked)
        .map_err(|error| format!("the module's names do not read: {error}"))?;
    Ok(unpacked)
}

/// `bytes` with the custom section `from` turned into one named `to`.
fn rewritten(
    bytes: &[u8],
    from: &str,
    to: &str,
    turn: impl Fn(&[u8]) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let mut module = wasm_encoder::Module::new();
    for payload in Parser::new(0).parse_all(bytes) {
        let payload = payload.map_err(|error| format!("the module is not valid: {error}"))?;
        if let Payload::CustomSection(section) = &payload
            && section.name() == from
        {
            module.section(&wasm_encoder::CustomSection {
                name: to.into(),
                data: turn(section.data())?.into(),
            });
        } else if let Some((id, range)) = payload.as_section() {
            module.section(&wasm_encoder::RawSection {
                id,
                data: &bytes[range.start as usize..range.end as usize],
            });
        }
    }
    Ok(module.finish())
}

/// `stack`, a trap's as V8 writes it, with the frames that only number their function
/// (`at wasm://wasm/HASH:wasm-function[12]:0x34`) named as V8 names them
/// (`at MODULE.FUNCTION (wasm://…)`), from the names `packed` in the module of each frame's URL.
/// A frame whose module's names do not read stays as it is.
pub fn named<'a>(stack: &str, module: impl Fn(&str) -> Option<&'a [u8]>) -> String {
    let mut wanted: HashMap<&str, HashSet<u32>> = HashMap::new();
    for frame in stack.lines().filter_map(numbered) {
        wanted.entry(frame.url).or_default().insert(frame.function);
    }
    let found: HashMap<&str, HashMap<u32, String>> = wanted
        .into_iter()
        .filter_map(|(url, functions)| Some((url, names(module(url)?, &functions)?)))
        .collect();
    let line = |line: &str| {
        let frame = numbered(line)?;
        let name = found.get(frame.url)?.get(&frame.function)?;
        Some(format!("    at {name} ({})", frame.place))
    };
    let lines: Vec<String> = stack
        .lines()
        .map(|written| line(written).unwrap_or_else(|| written.to_owned()))
        .collect();
    lines.join("\n")
}

/// A frame that numbers its function and does not name it.
struct Numbered<'a> {
    place: &'a str,
    url: &'a str,
    function: u32,
}

fn numbered(line: &str) -> Option<Numbered<'_>> {
    let place = line.trim_start().strip_prefix("at ")?;
    let (url, function) = place.split_once(":wasm-function[")?;
    Some(Numbered {
        place,
        url: url.starts_with("wasm://").then_some(url)?,
        function: function.split_once(']')?.0.parse().ok()?,
    })
}

/// The names of `functions`, by their indices, that are `packed` in the module `bytes`, each after
/// the module's.
fn names(bytes: &[u8], functions: &HashSet<u32>) -> Option<HashMap<u32, String>> {
    let section = Parser::new(0).parse_all(bytes).find_map(|payload| {
        let Payload::CustomSection(section) = payload.ok()? else {
            return None;
        };
        (section.name() == NAMES_SECTION).then(|| section.data())
    })?;
    let unpacked = unpack(section).ok()?;
    let mut prefix = String::new();
    let mut named = HashMap::new();
    for part in NameSectionReader::new(BinaryReader::new(&unpacked, 0)) {
        match part.ok()? {
            Name::Module { name, .. } => prefix = format!("{name}."),
            Name::Function(all) => {
                for function in all {
                    let function = function.ok()?;
                    if functions.contains(&function.index) {
                        named.insert(function.index, format!("{prefix}{}", function.name));
                    }
                }
            }
            _ => {}
        }
    }
    Some(named)
}
