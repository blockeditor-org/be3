//! What a frozen type was: its descriptor and golden bytes, recorded in its crate's
//! `schema.frozen`, which the test the derive adds for each frozen type checks the build
//! against (`check`).
//!
//! A record is the type's path, its golden bytes (each of its examples encoded: `golden` for
//! those of the descriptor recorded, `older` for those of descriptors before it), and the
//! definitions its descriptor holds:
//!
//! ```text
//! frozen crate::module::Point
//!   golden 4302000000830101000000
//! struct crate::module::Point
//!   1 y: i32
//!   2 x: i32
//!   3 label: option<text>
//! ```
//!
//! Once the descriptor has changed, the record also keeps the one the type froze with: a
//! `first root` line with the path it had then, and its definitions, their lines starting
//! `first `.
//!
//! The check refuses a build whose descriptor older builds could not read (`compatible`, against
//! both the descriptor recorded and the first), or
//! that no longer decodes every golden bytes ever recorded; while the descriptor is the one
//! recorded, each `golden` must also encode again as itself, which is the only check of a
//! hand-written impl's encoding. A change older builds still read fails it too, printing the
//! record to put in its place, so every change to a frozen type is seen and recorded.

use std::fmt::{self, Write as _};

use crate::describe::{Definition, Descriptor, FORMAT, Growth, Member, Shape, compatible};
use crate::{Decode, Encode, decode, encode};

/// The file beside a crate's `Cargo.toml` that holds its frozen types' records.
pub const FILE: &str = "schema.frozen";

/// How deep examples nest: lists, options and maps hold examples this many levels down, and
/// are empty below.
pub const EXAMPLE_DEPTH: u32 = 2;

const HEADER: &str = "\
# What each frozen Schema type of this crate was (be-wasm-schema's frozen.rs): its golden bytes,
# which every later build must still decode, and its descriptor, which every later build's is
# checked against. Written only by hand, from what a frozen type's test prints.
";

/// A frozen type's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub path: String,
    /// Its examples, encoded, when `descriptor` was recorded.
    pub golden: Vec<Vec<u8>>,
    /// Golden bytes of the descriptors before.
    pub older: Vec<Vec<u8>>,
    /// Rooted at `Shape::Named(path)`.
    pub descriptor: Descriptor,
    /// The descriptor when the type froze, once it has changed since, which every later build
    /// is checked against too: changes each compatible with the one before need not be with
    /// the first.
    pub first: Option<Descriptor>,
}

impl Record {
    /// The records in `text`, a `schema.frozen`.
    pub fn parse_all(text: &str) -> Result<Vec<Record>, String> {
        let mut records = Vec::new();
        let mut current: Option<Record> = None;
        // A definition being read, and whether it is the first descriptor's.
        let mut definition: Option<(String, Definition)> = None;
        let mut of_first = false;
        let finish = |current: &mut Option<Record>,
                      definition: &mut Option<(String, Definition)>,
                      of_first: bool| {
            if let (Some(record), Some((path, done))) = (current.as_mut(), definition.take()) {
                let descriptor = if of_first {
                    record.first.get_or_insert_with(|| Descriptor {
                        root: Shape::Named(record.path.clone()),
                        definitions: Default::default(),
                    })
                } else {
                    &mut record.descriptor
                };
                descriptor.definitions.insert(path, done);
            }
        };
        for (number, line) in text.lines().enumerate() {
            let fail = |what: &str| format!("{FILE}:{}: {what}: {line}", number + 1);
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(path) = line.strip_prefix("frozen ") {
                finish(&mut current, &mut definition, of_first);
                records.extend(current.take());
                current = Some(Record {
                    path: path.to_owned(),
                    golden: Vec::new(),
                    older: Vec::new(),
                    descriptor: Descriptor {
                        root: Shape::Named(path.to_owned()),
                        definitions: Default::default(),
                    },
                    first: None,
                });
                continue;
            }
            let Some(record) = current.as_mut() else {
                return Err(fail("not inside a record"));
            };
            if let Some(member) = line.strip_prefix("  ") {
                match (member.split_once(' '), definition.as_mut()) {
                    (Some(("golden", bytes)), None) => record
                        .golden
                        .push(unhex(bytes).ok_or_else(|| fail("not hex"))?),
                    (Some(("older", bytes)), None) => record
                        .older
                        .push(unhex(bytes).ok_or_else(|| fail("not hex"))?),
                    (_, Some((_, Definition::Struct { keeps_unknown, .. })))
                        if member == "keeps unknown" =>
                    {
                        *keeps_unknown = true
                    }
                    (_, Some((_, Definition::Enum { growth, .. })))
                        if let Some(read) = read_growth(member) =>
                    {
                        *growth = read
                    }
                    (
                        _,
                        Some((
                            _,
                            Definition::Struct {
                                fields: members, ..
                            },
                        )),
                    )
                    | (
                        _,
                        Some((
                            _,
                            Definition::Enum {
                                variants: members, ..
                            },
                        )),
                    ) => members.push(parse_member(member).map_err(|error| fail(&error))?),
                    _ => return Err(fail("not a line of a record")),
                }
                continue;
            }
            finish(&mut current, &mut definition, of_first);
            // The first descriptor's root, which a type that moved names by its old path.
            if let Some(root) = line.strip_prefix("first root ") {
                if let Some(record) = current.as_mut() {
                    record.first = Some(Descriptor {
                        root: Shape::Named(root.to_owned()),
                        definitions: Default::default(),
                    });
                }
                continue;
            }
            let (line, first) = match line.strip_prefix("first ") {
                Some(rest) => (rest, true),
                None => (line, false),
            };
            of_first = first;
            let (word, rest) = line
                .split_once(' ')
                .ok_or_else(|| fail("not a definition"))?;
            definition = Some(match word {
                "struct" => (
                    rest.to_owned(),
                    Definition::Struct {
                        keeps_unknown: false,
                        fields: Vec::new(),
                    },
                ),
                "enum" => (
                    rest.to_owned(),
                    Definition::Enum {
                        growth: Growth::Never,
                        variants: Vec::new(),
                    },
                ),
                "newtype" => {
                    let (path, inner) = rest
                        .split_once(": ")
                        .ok_or_else(|| fail("a newtype's field"))?;
                    let inner = Shape::parse(inner).map_err(|error| fail(&error))?;
                    (path.to_owned(), Definition::Newtype(inner))
                }
                _ => return Err(fail("not a definition")),
            });
        }
        finish(&mut current, &mut definition, of_first);
        records.extend(current);
        Ok(records)
    }

    /// The one record in `text`.
    pub fn parse(text: &str) -> Result<Record, String> {
        let mut records = Record::parse_all(text)?;
        match records.len() {
            1 => Ok(records.remove(0)),
            count => Err(format!("{count} records where one was expected")),
        }
    }

    pub fn to_text(&self) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "frozen {}", self.path);
        for bytes in &self.golden {
            let _ = writeln!(text, "  golden {}", hex(bytes));
        }
        for bytes in &self.older {
            let _ = writeln!(text, "  older {}", hex(bytes));
        }
        definitions_text(&self.descriptor, "", &mut text);
        if let Some(first) = &self.first {
            let _ = writeln!(text, "first root {}", first.root);
            definitions_text(first, "first ", &mut text);
        }
        text
    }
}

fn growth_word(growth: Growth) -> &'static str {
    match growth {
        Growth::Never => "closed",
        Growth::Refused => "grows",
        Growth::Kept => "open",
    }
}

fn read_growth(word: &str) -> Option<Growth> {
    [Growth::Never, Growth::Refused, Growth::Kept]
        .into_iter()
        .find(|growth| growth_word(*growth) == word)
}

/// A descriptor's definitions, each line that starts one after `prefix`.
fn definitions_text(descriptor: &Descriptor, prefix: &str, text: &mut String) {
    for (path, definition) in &descriptor.definitions {
        match definition {
            Definition::Struct {
                keeps_unknown,
                fields,
            } => {
                let _ = writeln!(text, "{prefix}struct {path}");
                if *keeps_unknown {
                    text.push_str("  keeps unknown\n");
                }
                for field in fields {
                    member_text(field, text);
                }
            }
            Definition::Enum { growth, variants } => {
                let _ = writeln!(text, "{prefix}enum {path}");
                let _ = writeln!(text, "  {}", growth_word(*growth));
                for variant in variants {
                    member_text(variant, text);
                }
            }
            Definition::Newtype(inner) => {
                let _ = writeln!(text, "{prefix}newtype {path}: {inner}");
            }
        }
    }
}

/// The format's version, the root's shape on a line, then the definitions as a record holds them.
impl fmt::Display for Descriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = format!("format {FORMAT}\n{}\n", self.root);
        definitions_text(self, "", &mut text);
        f.write_str(&text)
    }
}

/// `schema.frozen`'s text for `records`.
pub fn file_text(records: &[Record]) -> String {
    let mut text = HEADER.to_owned();
    for record in records {
        text.push('\n');
        text.push_str(&record.to_text());
    }
    text
}

fn member_text(member: &Member, text: &mut String) {
    let retired = if member.retired { "retired " } else { "" };
    let shape = member
        .shape
        .as_ref()
        .map_or_else(|| "?".to_owned(), ToString::to_string);
    let _ = write!(text, "  {} {retired}{}: {shape}", member.id, member.name);
    let mut flags = Vec::new();
    if member.critical {
        flags.push("critical".to_owned());
    }
    if member.no_copy {
        flags.push("no_copy".to_owned());
    }
    match &member.default {
        Some(bytes) if bytes.is_empty() => flags.push("default".to_owned()),
        Some(bytes) => flags.push(format!("default = {}", hex(bytes))),
        None => {}
    }
    if !flags.is_empty() {
        let _ = write!(text, " [{}]", flags.join(", "));
    }
    text.push('\n');
}

fn parse_member(line: &str) -> Result<Member, String> {
    let (id, rest) = line.split_once(' ').ok_or("no id")?;
    let id: u32 = id.parse().map_err(|_| "not an id")?;
    let (retired, rest) = match rest.strip_prefix("retired ") {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let (name, rest) = rest.split_once(": ").ok_or("no shape")?;
    // Flags close the line in brackets, which a shape may end in too.
    let is_flag = |flag: &str| {
        matches!(flag, "critical" | "no_copy" | "default") || flag.starts_with("default = ")
    };
    let (shape, flags) = match rest
        .strip_suffix(']')
        .and_then(|rest| rest.rsplit_once(" ["))
    {
        Some((shape, flags)) if flags.split(", ").all(is_flag) => (shape, flags),
        _ => (rest, ""),
    };
    let mut member = Member {
        id,
        name: name.to_owned(),
        shape: if shape == "?" {
            None
        } else {
            Some(Shape::parse(shape)?)
        },
        retired,
        critical: false,
        no_copy: false,
        default: None,
    };
    for flag in flags.split(", ").filter(|flag| !flag.is_empty()) {
        match flag {
            "critical" => member.critical = true,
            "no_copy" => member.no_copy = true,
            "default" => member.default = Some(Vec::new()),
            _ => {
                let bytes = flag.strip_prefix("default = ").ok_or("not a flag")?;
                member.default = Some(unhex(bytes).ok_or("not hex")?);
            }
        }
    }
    Ok(member)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

/// `now` with each retired member's shape taken from `recorded`, which knew it.
fn carry(recorded: &Descriptor, now: &Descriptor) -> Descriptor {
    let mut carried = now.clone();
    for (path, definition) in &mut carried.definitions {
        let members = match definition {
            Definition::Struct { fields, .. } => fields,
            Definition::Enum { variants, .. } => variants,
            Definition::Newtype(_) => continue,
        };
        let old = match recorded.definitions.get(path) {
            Some(Definition::Struct { fields, .. }) => fields,
            Some(Definition::Enum { variants, .. }) => variants,
            _ => continue,
        };
        for member in members.iter_mut().filter(|member| member.shape.is_none()) {
            if let Some(was) = old.iter().find(|was| was.id == member.id) {
                member.shape.clone_from(&was.shape);
                member.critical = was.critical;
                member.no_copy = was.no_copy;
                member.default.clone_from(&was.default);
            }
        }
    }
    carried
}

/// Bytes that live as long as a borrowing type's decode needs, in a test.
fn leaked(bytes: &[u8]) -> &'static [u8] {
    Box::leak(bytes.to_vec().into_boxed_slice())
}

/// The check the derive adds as a test for each frozen type, given whether `schema.lock` says that it
/// is frozen and its record in `schema.frozen`, if there is one: panics with what is wrong and what to
/// do.
pub fn check<T: Encode + Decode<'static>>(locked: bool, recorded: Option<&str>) {
    assert!(
        locked,
        "{} is frozen, and its crate's schema.lock does not say from which id on, so a field added later would not have to be one that may be missing: run ./scripts/verify, which writes it",
        std::any::type_name::<T>()
    );
    if let Err(message) = verdict::<T>(recorded) {
        panic!("{message}");
    }
}

/// What `check` finds: `Err` says what is wrong and what to do.
pub fn verdict<T: Encode + Decode<'static>>(recorded: Option<&str>) -> Result<(), String> {
    let now = Descriptor::of::<T>();
    let Shape::Named(path) = &now.root else {
        return Err(format!(
            "a frozen type is a struct, enum or newtype, not `{}`",
            now.root
        ));
    };
    let mut golden: Vec<Vec<u8>> = Vec::new();
    for example in T::examples(EXAMPLE_DEPTH) {
        let bytes = encode(&example).map_err(|error| format!("{path}'s example: {error}"))?;
        let back = decode::<T>(leaked(&bytes))
            .and_then(|back| encode(&back))
            .map_err(|error| format!("{path}'s example does not read back: {error}"))?;
        if back != bytes {
            return Err(format!(
                "{path}'s example reads back as other bytes: {} for {}",
                hex(&back),
                hex(&bytes)
            ));
        }
        if !golden.contains(&bytes) {
            golden.push(bytes);
        }
    }
    if golden.is_empty() {
        return Err(format!(
            "{path} is frozen, so its golden bytes are recorded, but it has no example: give each hand-written Encode it holds `examples`"
        ));
    }
    let fresh = Record {
        path: path.clone(),
        golden,
        older: Vec::new(),
        descriptor: now.clone(),
        first: None,
    };
    let Some(text) = recorded else {
        return Err(format!(
            "{path} is frozen, and its crate's {FILE} has no record of it: if main has one, put that back, else add this record to it, which every later build is checked against\n\n{}",
            fresh.to_text()
        ));
    };
    let record = Record::parse(text)?;
    let carried = carry(&record.descriptor, &now);
    let mut errors = compatible(&record.descriptor, &carried);
    if let Some(first) = &record.first {
        for error in compatible(first, &carry(first, &now)) {
            if !errors.contains(&error) {
                errors.push(format!("since it froze: {error}"));
            }
        }
    }
    for bytes in record.golden.iter().chain(&record.older) {
        if let Err(error) = decode::<T>(leaked(bytes)) {
            errors.push(format!(
                "golden bytes {} no longer decode: {error}",
                hex(bytes)
            ));
        }
    }
    let unchanged = carried == record.descriptor;
    if unchanged {
        for bytes in &record.golden {
            if let Ok(again) = decode::<T>(leaked(bytes)).and_then(|value| encode(&value))
                && &again != bytes
            {
                errors.push(format!(
                    "golden bytes {} encode again as {}: its encoding changed, which older builds would misread",
                    hex(bytes),
                    hex(&again)
                ));
            }
        }
    }
    if !errors.is_empty() {
        return Err(format!(
            "{path} is frozen, and older builds could not read what this build writes, or this build what they wrote. Undo the change or add a field instead, never edit the record:\n- {}",
            errors.join("\n- ")
        ));
    }
    let same_examples = fresh
        .golden
        .iter()
        .all(|bytes| record.golden.contains(bytes));
    if unchanged && same_examples && record.path == *path {
        return Ok(());
    }
    let mut older = Vec::new();
    for bytes in record.golden.iter().chain(&record.older) {
        if !fresh.golden.contains(bytes) && !older.contains(bytes) {
            older.push(bytes.clone());
        }
    }
    let first = match record.first {
        Some(first) => Some(first),
        None if !unchanged => Some(record.descriptor),
        None => None,
    };
    let updated = Record {
        older,
        descriptor: carried,
        first,
        ..fresh
    };
    Err(format!(
        "{path} changed in a way older builds still read: replace its record in its crate's {FILE} with this one, so later changes are checked against it\n\n{}",
        updated.to_text()
    ))
}
