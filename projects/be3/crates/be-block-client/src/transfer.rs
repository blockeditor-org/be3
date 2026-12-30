use std::{
    collections::{HashMap, HashSet},
    hash::BuildHasherDefault,
};

use be_block_content::{ARTIFACT, ARTIFACT_MADE, BlockMetadata, LOCAL_ID, THUMBNAIL};
use be_block_model::rewrite_stored;
use be_wasm_schema::{Key, Writer};
use uuid::Uuid;

pub const EXTENSION: &str = "block";

pub const MIME_TYPE: &str = "application/x-be3-block";

const MAGIC: &[u8] = b"be3 block file\n";

/// One block of a `BlockFile`. An older build reads past a field added here or there, so one whose
/// loss a person would notice, as an upload drops it, is `#[schema(critical)]`: that build then
/// refuses the file.
#[derive(Clone, Debug, PartialEq, Eq, be_wasm_schema::Schema)]
#[schema(frozen, drops_unknown = "a file is written once")]
pub struct SavedBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    #[schema(with = Option<u64>)]
    pub parent: Option<usize>,
    pub metadata: BlockMetadata,
    pub references: Vec<Uuid>,
    pub content: Option<Vec<u8>>,
    /// The block's signed log, opened, each entry as its author signed it in the block it was
    /// written in (`Peer::export_log`, `Peer::verify_exported`), a redacted one without what it
    /// said; empty for a block with none. History an import brought, written in other blocks,
    /// leads it, and the entries written in `id` follow.
    pub log: Vec<crate::ExportedEntry>,
}

/// What a block file holds after its `MAGIC`: a block, then all that is inside it, each after its
/// parent.
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, drops_unknown = "a file is written once")]
struct BlockFile {
    blocks: Vec<SavedBlock>,
}

pub fn encode(blocks: Vec<SavedBlock>) -> Vec<u8> {
    let mut w = Writer::new();
    w.bytes(MAGIC);
    w.field(Key::new(1), &BlockFile { blocks })
        .expect("a block file always encodes");
    w.into_bytes()
}

pub fn decode(bytes: &[u8]) -> Result<Vec<SavedBlock>, String> {
    let bytes = (bytes.strip_prefix(MAGIC)).ok_or("this is not a block file")?;
    let BlockFile { blocks } = be_wasm_schema::decode(bytes).map_err(|error| {
        eprintln!("be-block-client: a block file does not read: {error}");
        // One cut right after its magic misses its only value, as no version writes it.
        match error.is_newer() && !bytes.is_empty() {
            true => "another version made this block file, and this one can't read it",
            false => "this block file is damaged",
        }
    })?;
    if blocks.is_empty() || blocks.iter().skip(1).any(|block| block.parent.is_none()) {
        return Err("a block file holds one block and what is inside it".to_owned());
    }
    let mut seen = HashSet::new();
    for (index, block) in blocks.iter().enumerate() {
        if block.parent.is_some_and(|parent| parent >= index) {
            return Err("a block in the file comes before its parent".to_owned());
        }
        if !seen.insert(block.id) {
            return Err("the block file holds one block twice".to_owned());
        }
        // A block's log is its history, written in other blocks, then what was written in it: an
        // entry of another block's after its own would be history it never had.
        let mut entries = block.log.iter().map(|entry| entry.block);
        if entries.any(|written_in| written_in == block.id)
            && entries.any(|written_in| written_in != block.id)
        {
            return Err(
                "a log entry in the file written in another block follows its own".to_owned(),
            );
        }
    }
    Ok(blocks)
}

pub fn swap_ids(bytes: &[u8], ids: &HashMap<Uuid, Uuid>) -> Vec<u8> {
    IdSwap::new(ids).apply(bytes)
}

type Forms = HashMap<u64, Vec<(Vec<u8>, Vec<u8>)>, BuildHasherDefault<Spread>>;

pub struct IdSwap {
    forms: Forms,
}

impl IdSwap {
    pub fn new(ids: &HashMap<Uuid, Uuid>) -> Self {
        let mut forms = Forms::default();
        for (old, new) in ids {
            for (old, new) in [
                (
                    old.hyphenated().to_string().into_bytes(),
                    new.hyphenated().to_string().into_bytes(),
                ),
                (
                    old.simple().to_string().into_bytes(),
                    new.simple().to_string().into_bytes(),
                ),
                (old.as_bytes().to_vec(), new.as_bytes().to_vec()),
            ] {
                forms.entry(key(&old, 0)).or_default().push((old, new));
            }
        }
        Self { forms }
    }

    pub fn apply(&self, bytes: &[u8]) -> Vec<u8> {
        let forms = &self.forms;
        let mut out = Vec::with_capacity(bytes.len());
        let mut at = 0;
        let mut copied = 0;
        while at + KEY_END <= bytes.len() {
            let found = forms.get(&key(bytes, at)).and_then(|candidates| {
                candidates
                    .iter()
                    .find(|(old, _)| bytes[at..].starts_with(old))
            });
            match found {
                Some((old, new)) => {
                    out.extend_from_slice(&bytes[copied..at]);
                    out.extend_from_slice(new);
                    at += old.len();
                    copied = at;
                }
                None => at += 1,
            }
        }
        out.extend_from_slice(&bytes[copied..]);
        out
    }
}

const KEY_START: usize = 8;
const KEY_END: usize = 16;

fn key(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(
        bytes[at + KEY_START..at + KEY_END]
            .try_into()
            .expect("a key is eight bytes"),
    )
}

#[derive(Default)]
struct Spread(u64);

impl std::hash::Hasher for Spread {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

pub fn file_name(name: &str) -> String {
    let stem: String = name
        .trim()
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            character => character,
        })
        .collect();
    match stem.is_empty() {
        true => format!("block.{EXTENSION}"),
        false => format!("{stem}.{EXTENSION}"),
    }
}

/// `blocks` as new ones, with ids of their own wherever they name each other. The first is no
/// artifact of a source that is not among them, which would write over the copy.
pub fn renumber(blocks: Vec<SavedBlock>) -> Vec<SavedBlock> {
    let ids: HashMap<Uuid, Uuid> = blocks
        .iter()
        .map(|block| (block.id, Uuid::now_v7()))
        .collect();
    let swap = IdSwap::new(&ids);
    blocks
        .into_iter()
        .map(|block| {
            let mut metadata = block.metadata;
            metadata.remove(&LOCAL_ID);
            // A block file carries no thumbnail: the imported block draws its own.
            metadata.remove(&THUMBNAIL);
            if block.parent.is_none()
                && metadata
                    .get(&ARTIFACT)
                    .is_some_and(|artifact| !ids.contains_key(&*artifact.source))
            {
                metadata.remove(&ARTIFACT);
                metadata.remove(&ARTIFACT_MADE);
            }
            for value in metadata
                .defined
                .values_mut()
                .chain(metadata.derived.values_mut())
            {
                *value = swap.apply(value);
            }
            SavedBlock {
                id: ids[&block.id],
                block_type: block.block_type,
                parent: block.parent,
                metadata,
                references: block
                    .references
                    .iter()
                    .map(|reference| ids.get(reference).copied().unwrap_or(*reference))
                    .collect(),
                content: block.content.map(|bytes| {
                    // What is not a document (a file, a chat) names no parts of itself.
                    rewrite_stored(&bytes, |document| swap.apply(document))
                        .unwrap_or_else(|_| swap.apply(&bytes))
                }),
                // An import keeps the log as history from the block it was written in, which each
                // entry names (`ExportedEntry::block`).
                log: block.log,
            }
        })
        .collect()
}
