use std::{collections::HashMap, hash::BuildHasherDefault};

use be_block_content::{BlockMetadata, LOCAL_ID, THUMBNAIL};
use be_block_model::rewrite_stored;
use uuid::Uuid;

pub const EXTENSION: &str = "block";

pub const MIME_TYPE: &str = "application/x-be3-block";

const MAGIC: &[u8] = b"be3 block file\n";
const VERSION: u32 = 1;
const TOP: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Eq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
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

pub fn encode(blocks: &[SavedBlock]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend((blocks.len() as u32).to_le_bytes());
    for block in blocks {
        out.extend(block.id.as_bytes());
        out.extend(block.block_type.as_bytes());
        out.extend(
            block
                .parent
                .map_or(TOP, |parent| parent as u32)
                .to_le_bytes(),
        );
        let metadata = block.metadata.encode();
        out.extend((metadata.len() as u32).to_le_bytes());
        out.extend(metadata);
        out.extend((block.references.len() as u32).to_le_bytes());
        for reference in &block.references {
            out.extend(reference.as_bytes());
        }
        match &block.content {
            Some(content) => {
                out.push(1);
                out.extend((content.len() as u64).to_le_bytes());
                out.extend(content);
            }
            None => out.push(0),
        }
        out.extend((block.log.len() as u32).to_le_bytes());
        for entry in &block.log {
            out.extend(entry.organization.as_bytes());
            out.extend(entry.block.as_bytes());
            out.extend(entry.seq.to_le_bytes());
            out.extend(entry.id.as_bytes());
            out.extend(entry.author.as_bytes());
            out.extend(entry.arrival.to_le_bytes());
            match &entry.said {
                Some(said) => {
                    out.push(1);
                    out.extend(said.salt);
                    out.extend((said.bytes.len() as u64).to_le_bytes());
                    out.extend(&said.bytes);
                }
                None => out.push(0),
            }
            out.extend((entry.signature.len() as u32).to_le_bytes());
            out.extend(&entry.signature);
        }
    }
    out
}

pub fn decode(bytes: &[u8]) -> Result<Vec<SavedBlock>, String> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.take(MAGIC.len())? != MAGIC {
        return Err("this is not a block file".to_owned());
    }
    let version = reader.u32()?;
    if version != VERSION {
        return Err(format!(
            "this block file is version {version}, and this be reads version {VERSION}"
        ));
    }
    let count = reader.u32()? as usize;
    let mut blocks = Vec::new();
    for index in 0..count {
        let id = reader.uuid()?;
        let block_type = reader.uuid()?;
        let parent = match reader.u32()? {
            TOP => None,
            parent if (parent as usize) < index => Some(parent as usize),
            _ => return Err("a block in the file comes before its parent".to_owned()),
        };
        let length = reader.u32()? as usize;
        let metadata = BlockMetadata::decode(reader.take(length)?)
            .map_err(|error| format!("a block in the file has broken metadata: {error}"))?;
        let mut references = Vec::new();
        for _ in 0..reader.u32()? {
            references.push(reader.uuid()?);
        }
        let content = match reader.take(1)?[0] {
            0 => None,
            _ => {
                let length = usize::try_from(reader.u64()?)
                    .map_err(|_| "a block in the file is too large".to_owned())?;
                Some(reader.take(length)?.to_vec())
            }
        };
        let mut log = Vec::new();
        let mut own = false;
        for _ in 0..reader.u32()? {
            let organization = reader.uuid()?;
            let original = reader.uuid()?;
            // A block's log is its history, written in other blocks, then what was written in
            // it: an entry of another block's after its own would be history it never had.
            own |= original == id;
            if own && original != id {
                return Err(
                    "a log entry in the file written in another block follows its own".to_owned(),
                );
            }
            let seq = reader.u64()?;
            let id = reader.uuid()?;
            let author = reader.uuid()?;
            let arrival = reader.u64()? as i64;
            let said = match reader.take(1)?[0] {
                0 => None,
                _ => {
                    let salt = reader
                        .take(crate::LOG_SALT_BYTES)?
                        .try_into()
                        .expect("the salt is taken whole");
                    let length = usize::try_from(reader.u64()?)
                        .map_err(|_| "an entry in the file is too large".to_owned())?;
                    Some(crate::Said {
                        salt,
                        bytes: reader.take(length)?.to_vec(),
                    })
                }
            };
            let length = reader.u32()? as usize;
            let signature = reader.take(length)?.to_vec();
            log.push(crate::ExportedEntry {
                organization,
                block: original,
                seq,
                id,
                author,
                arrival,
                said,
                signature,
            });
        }
        blocks.push(SavedBlock {
            id,
            block_type,
            parent,
            metadata,
            references,
            content,
            log,
        });
    }
    let mut seen = std::collections::HashSet::new();
    if blocks.iter().any(|block| !seen.insert(block.id)) {
        return Err("the block file holds one block twice".to_owned());
    }
    if reader.at != bytes.len() {
        return Err("the block file has more in it than its blocks".to_owned());
    }
    if blocks.is_empty() || blocks.iter().skip(1).any(|block| block.parent.is_none()) {
        return Err("a block file holds one block and what is inside it".to_owned());
    }
    Ok(blocks)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())
            .ok_or("the block file ends early")?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn uuid(&mut self) -> Result<Uuid, String> {
        Ok(Uuid::from_slice(self.take(16)?).unwrap())
    }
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
