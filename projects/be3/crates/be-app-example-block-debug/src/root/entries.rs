use std::collections::HashSet;
use std::fmt::Write as _;

use be_sdk_beui::be_block_content::be_block_model::read_stored;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::{BlockInfo, BlockParent, HeadRead};
use be_wasm_schema::{Error, ItemsReader, Key, Reader, Value, Wire};
use uuid::Uuid;

const SHOWN_BYTES: usize = 32;
const OPEN_DEPTH: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) key: String,
    pub(crate) value: String,
    pub(crate) children: Vec<Entry>,
}

impl Entry {
    fn leaf(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            children: Vec::new(),
        }
    }

    fn branch(key: impl Into<String>, value: impl Into<String>, children: Vec<Entry>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            children,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) path: String,
    pub(crate) label: String,
    pub(crate) depth: usize,
    pub(crate) expandable: bool,
    pub(crate) expanded: bool,
}

fn type_name(types: &dyn BlockTypes, block_type: Uuid) -> String {
    match types.display_name(block_type) {
        Some(name) => format!("{name} ({block_type})"),
        None => block_type.to_string(),
    }
}

pub(crate) fn block(info: Option<&BlockInfo>, types: &dyn BlockTypes) -> Entry {
    let Some(info) = info else {
        return Entry::leaf("block", "loading");
    };
    let parent = match info.parent {
        Some(BlockParent::Root) => "root".to_owned(),
        Some(BlockParent::Detached) => "detached".to_owned(),
        Some(BlockParent::Unfiled) => "unfiled".to_owned(),
        Some(BlockParent::Block(parent)) => parent.to_string(),
        None => "unknown".to_owned(),
    };
    let references = info
        .references
        .iter()
        .enumerate()
        .map(|(index, reference)| Entry::leaf(index.to_string(), reference.to_string()))
        .collect::<Vec<_>>();
    let mut children = vec![
        Entry::leaf("id", info.id.to_string()),
        Entry::leaf("type", type_name(types, info.block_type)),
        Entry::leaf(
            "author",
            info.author
                .map_or_else(|| "unknown".to_owned(), |author| author.to_string()),
        ),
        Entry::leaf("parent", parent),
        Entry::leaf("name", info.name().unwrap_or_default()),
        Entry::leaf("named by hand", info.named_by_hand().to_string()),
        Entry::leaf("access", info.access.label()),
        Entry::branch("references", format!("[{}]", references.len()), references),
    ];
    if let Some(artifact) = info.artifact() {
        children.push(Entry::leaf(
            "artifact of",
            format!(
                "{} {}",
                type_name(types, artifact.source_type),
                *artifact.source
            ),
        ));
    }
    Entry::branch("block", String::new(), children)
}

pub(crate) fn content(head: &HeadRead, types: &dyn BlockTypes) -> Entry {
    let content = match head {
        Ok(Some(content)) => content,
        Ok(None) => return Entry::leaf("content", "nothing saved yet"),
        Err(error) => return Entry::leaf("content", format!("unreadable: {error}")),
    };
    let mut children = vec![
        Entry::leaf("type", type_name(types, content.content_type)),
        Entry::leaf(
            "commit",
            content
                .commit
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        ),
        Entry::leaf("size", format!("{} bytes", content.bytes.len())),
    ];
    // A document's fields by their ids, as nothing here knows its type; any other content is
    // its own bytes.
    let fields = read_stored(&content.bytes)
        .ok()
        .and_then(|message| fields(Value::outermost(Wire::Message, &message).ok()?).ok());
    match fields {
        Some(fields) => children.extend(fields),
        None => children.push(Entry::leaf("bytes", hex(&content.bytes))),
    }
    Entry::branch("content", String::new(), children)
}

fn field_name(key: Key) -> String {
    match key.critical {
        true => format!("{} critical", key.id),
        false => key.id.to_string(),
    }
}

fn fields(message: Value<'_>) -> Result<Vec<Entry>, Error> {
    let mut reader = Reader::of(message)?;
    let mut entries = Vec::new();
    while !reader.is_empty() {
        let (key, value) = reader.field()?;
        entries.push(stored(field_name(key), value)?);
    }
    Ok(entries)
}

fn stored(key: String, value: Value<'_>) -> Result<Entry, Error> {
    let shown = match value {
        Value::Empty => "empty".to_owned(),
        Value::Fixed8(value) => value.to_string(),
        Value::Fixed16(value) => value.to_string(),
        Value::Fixed32(value) => format!("{value} ({:e})", f32::from_bits(value)),
        Value::Fixed64(value) => format!("{value} ({:e})", f64::from_bits(value)),
        Value::Fixed128(value) => Uuid::from_bytes(value.to_le_bytes()).to_string(),
        Value::Reference(reference) => format!("block {}", Uuid::from_bytes(reference.0)),
        Value::Bytes(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => format!("{text:?}"),
            Err(_) => hex(bytes),
        },
        Value::Packed(packed) => hex(packed.bytes),
        Value::Parts(parts) => hex(parts),
        Value::Message(_) => {
            let fields = fields(value)?;
            return Ok(Entry::branch(key, format!("{{{}}}", fields.len()), fields));
        }
        Value::List(list) => {
            let mut items = ItemsReader::any(list)?;
            let mut entries = Vec::new();
            while let Some(item) = items.next() {
                entries.push(stored(entries.len().to_string(), item?)?);
            }
            items.finish()?;
            return Ok(Entry::branch(key, format!("[{}]", entries.len()), entries));
        }
    };
    Ok(Entry::leaf(key, shown))
}

fn hex(bytes: &[u8]) -> String {
    let mut shown = String::new();
    for byte in bytes.iter().take(SHOWN_BYTES) {
        let _ = write!(shown, "{byte:02x}");
    }
    if bytes.len() > SHOWN_BYTES {
        shown.push('…');
    }
    format!("{} bytes {shown}", bytes.len())
}

pub(crate) fn rows(roots: &[Entry], toggled: &HashSet<String>) -> Vec<Row> {
    let mut rows = Vec::new();
    for root in roots {
        push(&mut rows, toggled, root.key.clone(), root, 0);
    }
    rows
}

fn push(rows: &mut Vec<Row>, toggled: &HashSet<String>, path: String, entry: &Entry, depth: usize) {
    let expandable = !entry.children.is_empty();
    let expanded = expandable && toggled.contains(&path) != (depth < OPEN_DEPTH);
    let label = match entry.value.is_empty() {
        true => entry.key.clone(),
        false => format!("{} {}", entry.key, entry.value),
    };
    rows.push(Row {
        path: path.clone(),
        label,
        depth,
        expandable,
        expanded,
    });
    if !expanded {
        return;
    }
    for (index, child) in entry.children.iter().enumerate() {
        push(rows, toggled, format!("{path}.{index}"), child, depth + 1);
    }
}
