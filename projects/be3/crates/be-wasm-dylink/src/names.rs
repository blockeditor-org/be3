//! The names of a module's functions, kept compressed in a section of its own (`NAMES_SECTION`) in
//! place of its name section, which V8 holds in memory whole for as long as it holds the module. A
//! release build keeps them so (`package-tools names`); a trap's stack is given its names back as
//! it is reported (`named`), and a profile's module as it is compiled (`unpacked`).

use std::{
    collections::HashMap,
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
pub fn named<'a>(stack: &str, module: impl Fn(&str) -> Option<&'a [u8]>) -> String {
    let mut modules = HashMap::new();
    let mut line = |line: &str| {
        let place = line.trim_start().strip_prefix("at wasm://")?;
        let place = &line[line.len() - place.len() - "wasm://".len()..];
        let (url, function) = place.split_once(":wasm-function[")?;
        let index: u32 = function.split_once(']')?.0.parse().ok()?;
        let names = modules
            .entry(url.to_owned())
            .or_insert_with(|| module(url).and_then(names).unwrap_or_default());
        Some(format!("    at {} ({place})", names.get(&index)?))
    };
    let lines: Vec<String> = stack
        .lines()
        .map(|written| line(written).unwrap_or_else(|| written.to_owned()))
        .collect();
    lines.join("\n")
}

/// The names `packed` in the module `bytes`, by their functions' indices, each after the module's.
fn names(bytes: &[u8]) -> Option<HashMap<u32, String>> {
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
            Name::Function(functions) => {
                for function in functions {
                    let function = function.ok()?;
                    named.insert(function.index, format!("{prefix}{}", function.name));
                }
            }
            _ => {}
        }
    }
    Some(named)
}
