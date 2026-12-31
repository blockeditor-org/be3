//! Splitting a document's stored form into parts, so a save rewrites only the
//! parts holding what changed.
//!
//! The stored form is one message, encoded alone (be-wasm-schema's `encode`). A part holds one
//! value of it, encoded so too. Where a value moved into parts of its own, what held it holds a
//! `Wire::Parts` value instead, of the wire type it stands for (1 byte) and the SHA-256 of each
//! part's bytes: the value's contents are those of its parts, one after another. A part named so
//! may itself hold a `Wire::Parts`, an index level of a long one.
//!
//! What moves:
//!
//! - a list object larger than `TARGET`: the message an item of a list holds in one of its
//!   fields, whole in a part of its own;
//! - a list larger than `MAX`, split after items whose key hashes below a threshold, as a prolly
//!   tree does: an object's or a map entry's key is its first field when that is a UUID (its id),
//!   any other item's key is the item. Each part holds a list of its items;
//! - bytes or packed numbers larger than `MAX` (`Text`, `RichText`'s text, a `Series` of
//!   numbers), by content-defined chunking.
//!
//! Every decision depends only on nearby content, so an edit changes the part holding it and
//! the parts on the path up to the root.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    ops::Range,
    rc::Rc,
};

use be_lib_parts::{ChunkerConfig, Hash, LoadedPart, PartRef, first_chunk};
use be_wasm_schema::{Error, Items, Key, MAX_DEPTH, Number, Reader, Wire, Writer};
use uuid::Uuid;

use crate::Misread;

/// The part size a list aims for: parts average between half of it and it.
const TARGET: usize = 32 * 1024;
/// A list, bytes or packed numbers larger than this split.
const MAX: usize = 64 * 1024;
/// A part grows past this only if no item fits a boundary sooner, which with
/// boundaries every `TARGET` on average is rare.
const CAP: usize = 4 * MAX;
const BYTES: ChunkerConfig = ChunkerConfig {
    minimum: 16 * 1024,
    average: 16 * 1024,
    maximum: MAX,
};
/// The most parts a `Wire::Parts` value names before it gets an index level.
const FANOUT: usize = 64;

/// One part of a document's stored form, with the parts its bytes name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentPart {
    hash: Hash,
    bytes: Vec<u8>,
    references: Vec<Uuid>,
    children: Vec<DocumentPart>,
}

/// A part's bytes: a value of wire type `wire`, of `contents`, encoded alone.
fn part_bytes(wire: Wire, contents: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.raw_field(Key::new(1), wire, contents);
    w.into_bytes()
}

impl DocumentPart {
    fn new(wire: Wire, contents: &[u8], mut children: Vec<DocumentPart>) -> Self {
        let mut seen = HashSet::new();
        children.retain(|child| seen.insert(child.hash));
        let bytes = part_bytes(wire, contents);
        let references = crate::references::within(&bytes);
        Self {
            hash: Hash::of(&bytes),
            bytes,
            references,
            children,
        }
    }

    /// As `new`, from the last split where it made the same part (`Chunked`).
    fn list(contents: &[u8], mut children: Vec<DocumentPart>, chunking: &mut Chunking) -> Self {
        let part = match chunking.before.lists.remove(ListPart::found_by(contents)) {
            Some(held) if held.contents == contents => held,
            _ => {
                let bytes = part_bytes(Wire::List, contents);
                ListPart {
                    contents: contents.to_vec(),
                    hash: hashed(&bytes),
                    references: crate::references::within(&bytes),
                }
            }
        };
        let mut seen = HashSet::new();
        children.retain(|child| seen.insert(child.hash));
        let made = Self {
            hash: part.hash,
            bytes: part_bytes(Wire::List, contents),
            references: part.references.clone(),
            children,
        };
        let key = ListPart::found_by(contents).to_vec();
        chunking.now.lists.insert(key, part);
        made
    }

    /// The part holding `chunk`, a stretch of long bytes, whose part hashes to `hash` as they
    /// were chunked before (`Chunked`): it names nothing and references nothing.
    fn chunk(wire: Wire, chunk: &[u8], hash: Hash) -> Self {
        Self {
            hash,
            bytes: part_bytes(wire, chunk),
            references: Vec::new(),
            children: Vec::new(),
        }
    }

    /// The SHA-256 of the part's bytes, which is how its parent names it.
    pub fn hash(&self) -> Hash {
        self.hash
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The blocks this part's own bytes reference, not its children's.
    pub fn references(&self) -> &[Uuid] {
        &self.references
    }

    /// The parts this one names, each once, in the order it names them.
    pub fn children(&self) -> &[DocumentPart] {
        &self.children
    }

    /// The stored bytes: this part's bytes, then each child's, so the root
    /// comes first and every part's bytes precede the parts it names.
    pub fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.bytes);
        for child in &self.children {
            child.write(out);
        }
    }

    /// The part as the vault saves it, whose leaves in order are `write`'s
    /// bytes: a part with children or references is a node of its own bytes
    /// and then its children, listing its references. A part in `saved` is
    /// handed back as it was saved, references and all.
    pub(crate) fn store(self, saved: &HashMap<Hash, PartRef>) -> be_lib_parts::Part<'static> {
        if let Some(reference) = saved.get(&self.hash) {
            return be_lib_parts::Part::Reused(*reference);
        }
        let own = be_lib_parts::Part::Bytes(Cow::Owned(self.bytes));
        if self.children.is_empty() && self.references.is_empty() {
            return own;
        }
        let mut parts = Vec::with_capacity(self.children.len() + 1);
        parts.push(own);
        parts.extend(self.children.into_iter().map(|child| child.store(saved)));
        be_lib_parts::Part::Node {
            parts,
            references: self.references,
        }
    }

    /// This part and every part below it, depth first, parents before
    /// children. A part named from two places appears twice.
    pub fn all(&self) -> Vec<&DocumentPart> {
        let mut out = Vec::new();
        let mut stack = vec![self];
        while let Some(part) = stack.pop() {
            out.push(part);
            stack.extend(part.children.iter().rev());
        }
        out
    }
}

/// The parts `document`, a message encoded alone, is saved in.
pub(crate) fn split_document(document: &[u8], chunked: &std::sync::Mutex<Chunked>) -> DocumentPart {
    let held = || {
        chunked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let mut chunking = Chunking {
        before: std::mem::take(&mut *held()),
        now: Chunked::default(),
    };
    let mut children = Vec::new();
    let (_, _, fields) = Reader::new(document).raw_field().expect(WELL_FORMED);
    let root = message(fields, false, &mut children, &mut chunking).expect(WELL_FORMED);
    *held() = chunking.now;
    DocumentPart::new(Wire::Message, &root, children)
}

/// The long byte strings a document's last split chunked (`Text` fields, mostly), each with its
/// chunks and the hash of each one's part, which the document keeps (`Document::chunked`): the
/// next split of a string that changed a little chunks and hashes only around what changed,
/// rather than all of it, so sealing a keystroke into a long text costs the keystroke.
#[derive(Debug, Default)]
pub(crate) struct Chunked {
    strings: Vec<ChunkedString>,
    /// The parts it made of long lists, by what their first item starts with: one that is as it was
    /// (a layer's pixels, where a text was typed) is not hashed again.
    lists: HashMap<Vec<u8>, ListPart>,
}

#[derive(Debug)]
struct ListPart {
    contents: Vec<u8>,
    hash: Hash,
    references: Vec<Uuid>,
}

impl ListPart {
    /// Enough of a part's start to hold the id or the place of its first item.
    fn found_by(contents: &[u8]) -> &[u8] {
        &contents[..contents.len().min(48)]
    }
}

#[derive(Debug)]
struct ChunkedString {
    wire: Wire,
    bytes: Vec<u8>,
    chunks: Vec<(Range<usize>, Hash)>,
}

/// A split under way: the strings the last one chunked, and those this one has.
struct Chunking {
    before: Chunked,
    now: Chunked,
}

/// How many chunks and parts of lists were hashed anew, for the tests that count what a seal costs.
#[cfg(test)]
pub(crate) mod counted {
    thread_local! {
        pub(crate) static HASHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    pub(crate) fn hashed() -> usize {
        HASHED.with(std::cell::Cell::get)
    }
}

/// The hash naming the part that holds `chunk`.
fn chunk_hash(wire: Wire, chunk: &[u8]) -> Hash {
    hashed(&part_bytes(wire, chunk))
}

fn hashed(part: &[u8]) -> Hash {
    #[cfg(test)]
    counted::HASHED.with(|hashed| hashed.set(hashed.get() + 1));
    Hash::of(part)
}

impl Chunked {
    /// The chunks `split` cuts `bytes` into, each with its part's hash: what a string it holds
    /// chunked to where `bytes` is the same, and anew only from the chunk an edit starts in to
    /// the first old boundary past it in what the edit left alone. A chunk's end depends only on
    /// its own bytes, and on whether the bytes end there, so from a chunk's start in the same
    /// bytes to the end the chunks are the same.
    fn chunk(&self, wire: Wire, bytes: &[u8]) -> Vec<(Range<usize>, Hash)> {
        let common = |held: &ChunkedString| {
            let prefix = held
                .bytes
                .iter()
                .zip(bytes)
                .take_while(|(old, new)| old == new)
                .count();
            let room = held.bytes.len().min(bytes.len()) - prefix;
            let suffix = held
                .bytes
                .iter()
                .rev()
                .zip(bytes.iter().rev())
                .take(room)
                .take_while(|(old, new)| old == new)
                .count();
            (prefix, suffix)
        };
        let closest = self
            .strings
            .iter()
            .filter(|held| held.wire == wire)
            .map(|held| (held, common(held)))
            .max_by_key(|(_, (prefix, suffix))| prefix + suffix);
        let Some((held, (prefix, suffix))) = closest else {
            return anew(wire, bytes, 0, None).chunks;
        };
        if prefix == bytes.len() && prefix == held.bytes.len() {
            return held.chunks.clone();
        }
        // The chunks wholly before the edit, but the last of the old bytes, which their end
        // cut there.
        let mut chunks: Vec<_> = held
            .chunks
            .iter()
            .take_while(|(range, _)| range.end <= prefix && range.end < held.bytes.len())
            .cloned()
            .collect();
        let start = chunks.last().map_or(0, |(range, _)| range.end);
        // Where the old chunks start in what the edit left alone, by where that starts in the
        // new bytes.
        let unedited = held.bytes.len() - suffix;
        let shift = |at: usize| at + bytes.len() - held.bytes.len();
        let resume: Vec<(usize, usize)> = held
            .chunks
            .iter()
            .enumerate()
            .filter(|(_, (range, _))| range.start >= unedited && range.start > 0)
            .map(|(index, (range, _))| (shift(range.start), index))
            .collect();
        let rest = anew(wire, bytes, start, Some(&resume));
        for (range, hash) in rest.chunks {
            chunks.push((range, hash));
        }
        if let Some(index) = rest.resumed {
            chunks.extend(
                held.chunks[index..]
                    .iter()
                    .map(|(range, hash)| (shift(range.start)..shift(range.end), *hash)),
            );
        }
        chunks
    }

    /// Keeps `bytes`, chunked as `chunks`, for the next split.
    fn keep(&mut self, wire: Wire, bytes: Vec<u8>, chunks: Vec<(Range<usize>, Hash)>) {
        self.strings.push(ChunkedString {
            wire,
            bytes,
            chunks,
        });
    }
}

/// What chunking a string anew from a point found: the chunks it cut and hashed, and the old
/// chunk it met the old chunking again at, from which on the old chunks stand.
struct Anew {
    chunks: Vec<(Range<usize>, Hash)>,
    resumed: Option<usize>,
}

/// Chunks `bytes` from `start`, hashing each chunk, to their end, or to where a chunk starts at
/// one of `resume`'s points (a point in the new bytes, and the old chunk starting there).
fn anew(wire: Wire, bytes: &[u8], mut start: usize, resume: Option<&[(usize, usize)]>) -> Anew {
    let mut chunks = Vec::new();
    while start < bytes.len() {
        if let Some(&(_, index)) = resume
            .into_iter()
            .flatten()
            .find(|(point, _)| *point == start)
        {
            return Anew {
                chunks,
                resumed: Some(index),
            };
        }
        let end = start + first_chunk(&bytes[start..], BYTES);
        chunks.push((start..end, chunk_hash(wire, &bytes[start..end])));
        start = end;
    }
    Anew {
        chunks,
        resumed: None,
    }
}

/// Whether an item whose key hashes to `key` ends a part when parts hold
/// `2^level` items on average.
fn ends_part(key: &[u8], level: u32) -> bool {
    if level == 0 {
        return true;
    }
    let hash = Hash::of(key);
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash.as_bytes()[..8]);
    u64::from_be_bytes(first).leading_zeros() >= level
}

/// The level that makes parts of items averaging `item` bytes come to between
/// half of `TARGET` and `TARGET`.
fn level(item: usize) -> u32 {
    (TARGET / item.max(1)).max(1).ilog2()
}

/// Whether a list object never ends a part, in any list whose objects are
/// small enough to share parts.
#[cfg(test)]
pub(crate) fn never_ends_part(id: crate::ObjectId) -> bool {
    !ends_part(id.as_uuid().as_bytes(), 1)
}

/// The document's own encoding is always well formed: this build wrote it, and what it kept of
/// a newer one's was read before it was kept.
const WELL_FORMED: &str = "a document's own encoding is well formed";

/// A message's fields with what is too large in them moved into parts, pushed onto `children`.
/// `item` is whether it is an item of a list, whose large messages move whole. Nothing in a
/// value no larger than `TARGET` moves, so those are copied as they are.
fn message(
    fields: &[u8],
    item: bool,
    children: &mut Vec<DocumentPart>,
    chunking: &mut Chunking,
) -> Result<Vec<u8>, Error> {
    let mut out = Writer::new();
    let mut reader = Reader::new(fields);
    while !reader.is_empty() {
        let (key, wire, contents) = reader.raw_field()?;
        if contents.len() <= TARGET {
            out.raw_field(key, wire, contents);
            continue;
        }
        let parts = match wire {
            Wire::Bytes | Wire::Packed if contents.len() > MAX => {
                let chunks = chunking.before.chunk(wire, contents);
                let parts = chunks
                    .iter()
                    .map(|(range, hash)| DocumentPart::chunk(wire, &contents[range.clone()], *hash))
                    .collect();
                chunking.now.keep(wire, contents.to_vec(), chunks);
                parts
            }
            Wire::Message => {
                let mut named = Vec::new();
                let left = message(contents, false, &mut named, chunking)?;
                if !item {
                    children.extend(named);
                    out.raw_field(key, wire, &left);
                    continue;
                }
                vec![DocumentPart::new(wire, &left, named)]
            }
            Wire::List => match list(contents, children, chunking)? {
                Shrunk::Whole(left) => {
                    out.raw_field(key, wire, &left);
                    continue;
                }
                Shrunk::Parts(parts) => parts,
            },
            _ => {
                out.raw_field(key, wire, contents);
                continue;
            }
        };
        out.raw_field(key, Wire::Parts, &name(wire, parts, children));
    }
    Ok(out.into_bytes())
}

/// What is left of a list: its contents, or the parts holding its items.
enum Shrunk {
    Whole(Vec<u8>),
    Parts(Vec<DocumentPart>),
}

fn list(
    contents: &[u8],
    children: &mut Vec<DocumentPart>,
    chunking: &mut Chunking,
) -> Result<Shrunk, Error> {
    struct Item<'a> {
        /// As the list writes it.
        bytes: Vec<u8>,
        /// Its id, or none for one keyed by what it is.
        id: Option<&'a [u8]>,
        children: Vec<DocumentPart>,
    }
    let Items { wire, bytes, .. } = Items::of(contents)?;
    let mut items = Reader::new(bytes);
    let mut held = Vec::new();
    let mut size = 0;
    while !items.is_empty() {
        let item = items.raw_value(wire)?;
        let mut named = Vec::new();
        let mut out = Writer::new();
        match wire == Wire::Message && item.len() > TARGET {
            true => out.raw_value(wire, &message(item, true, &mut named, chunking)?),
            false => out.raw_value(wire, item),
        }
        let bytes = out.into_bytes();
        size += bytes.len();
        held.push(Item {
            bytes,
            id: (wire == Wire::Message).then(|| id_of(item)).flatten(),
            children: named,
        });
    }
    if size <= MAX {
        let mut whole = Writer::new();
        whole.list_header(wire, held.len());
        for item in held {
            whole.bytes(&item.bytes);
            children.extend(item.children);
        }
        return Ok(Shrunk::Whole(whole.into_bytes()));
    }
    let level = level(contents.len() / held.len().max(1));
    let last = held.len() - 1;
    let mut parts = Vec::new();
    let mut items = Vec::new();
    let mut count = 0;
    let mut named = Vec::new();
    for (index, item) in held.into_iter().enumerate() {
        items.extend_from_slice(&item.bytes);
        count += 1;
        named.extend(item.children);
        let key = item.id.unwrap_or(&item.bytes);
        if items.len() >= CAP || index == last || ends_part(key, level) {
            let mut part = Writer::new();
            part.list_header(wire, count);
            part.bytes(&std::mem::take(&mut items));
            let named = std::mem::take(&mut named);
            parts.push(DocumentPart::list(&part.into_bytes(), named, chunking));
            count = 0;
        }
    }
    Ok(Shrunk::Parts(parts))
}

/// The id a message is keyed by: its first field, when that is a UUID.
fn id_of(item: &[u8]) -> Option<&[u8]> {
    match Reader::new(item).raw_field().ok()? {
        (_, Wire::Fixed128, id) => Some(id),
        _ => None,
    }
}

/// The contents of the `Wire::Parts` value that stands for a value of wire type `wire` held in
/// `parts`, which are pushed onto `children`; grouped into index parts while there are more
/// than `FANOUT`, so no part has more than a few dozen children.
fn name(wire: Wire, mut parts: Vec<DocumentPart>, children: &mut Vec<DocumentPart>) -> Vec<u8> {
    let names = |parts: &[DocumentPart]| {
        let mut contents = Vec::with_capacity(1 + parts.len() * Hash::LEN);
        contents.push(wire as u8);
        for part in parts {
            contents.extend_from_slice(part.hash.as_bytes());
        }
        contents
    };
    while parts.len() > FANOUT {
        let mut index = Vec::new();
        let mut group = Vec::new();
        let last = parts.len() - 1;
        for (position, part) in parts.into_iter().enumerate() {
            let ends = position == last
                || group.len() + 1 >= 4 * FANOUT
                || ends_part(part.hash.as_bytes(), FANOUT.ilog2() - 1);
            group.push(part);
            if ends {
                let contents = names(&group);
                index.push(DocumentPart::new(
                    Wire::Parts,
                    &contents,
                    std::mem::take(&mut group),
                ));
            }
        }
        parts = index;
    }
    let contents = names(&parts);
    children.extend(parts);
    contents
}

/// The deepest parts may nest, a part naming a part naming a part: at most one for each value
/// that nests, which are at most `MAX_DEPTH` deep, and as many again for the index levels of the
/// long lists among them.
pub(crate) const DEEPEST_PARTS: usize = 2 * MAX_DEPTH as usize;

/// The most bytes that parts named more than once may add to a document as
/// it is read: 16 times the stored bytes, and at least 64 MiB, so a document
/// that names its parts over and over (a blank grid) loads, and a small stream
/// that would grow without bound is refused early.
pub(crate) fn most_repeated(stored: usize) -> usize {
    stored.saturating_mul(16).max(64 << 20)
}

/// Reads a document's stored bytes, written by `DocumentPart::write`: its parts, the root
/// first. Returns the document as if it had been saved as one value, the message its root type
/// encodes to.
///
/// `write` puts each part's children right after it, each once, in the order
/// the part first names them, so a name is found where its part sits, and
/// the part's bytes must hash to it. Bytes left after the root's last part,
/// parts nested deeper than `DEEPEST_PARTS`, or repeats past `most_repeated`
/// are refused, as are values nested past `MAX_DEPTH` and lists that do not hold what they
/// claim.
pub fn read(bytes: &[u8]) -> Result<Vec<u8>, Misread> {
    read_whole(bytes).map(|whole| whole.bytes)
}

pub(crate) fn read_whole(bytes: &[u8]) -> Result<Whole, Misread> {
    read_within(bytes, most_repeated(bytes.len()))
}

/// A document put back together from its parts (`read`).
pub(crate) struct Whole {
    pub(crate) bytes: Vec<u8>,
    /// How many levels of messages and lists nest in it, or `u32::MAX` where one of its values is
    /// of no form this build knows: so no value in it need be walked again for its own
    /// (`be_wasm_schema::levels`).
    pub(crate) levels: u32,
    /// Where each part is in the stored bytes, in order, and its hash.
    pub(crate) hashes: Vec<(Range<usize>, Hash)>,
}

/// A document's stored bytes with `rewrite` made of the document as one value, which must leave its
/// length alone (an id for another): each part is named by the hash of its bytes, so a change in
/// one is a change in all that name it.
pub fn rewrite_stored(
    bytes: &[u8],
    rewrite: impl FnOnce(&[u8]) -> Vec<u8>,
) -> Result<Vec<u8>, Misread> {
    let document = read(&rewrite(&read(bytes)?))?;
    let mut out = Vec::with_capacity(bytes.len());
    split_document(&document, &std::sync::Mutex::default()).write(&mut out);
    Ok(out)
}

/// `read`, letting repeated parts add at most `most_repeated` bytes.
pub(crate) fn read_within(bytes: &[u8], most_repeated: usize) -> Result<Whole, Misread> {
    let mut joining = Joining {
        stored: bytes,
        read: 0,
        hashes: Vec::new(),
        levels: 0,
        repeated: 0,
        most_repeated,
        parts: 0,
    };
    let (wire, contents, _) = joining.next_part()?;
    if !matches!(wire, Wire::Message | Wire::Empty) {
        return Err(Misread::Damaged);
    }
    let whole = joining.join(wire, contents, 0, &mut HashMap::new())?;
    match joining.read == bytes.len() {
        true => Ok(Whole {
            bytes: part_bytes(wire, &whole),
            levels: joining.levels,
            hashes: joining.hashes,
        }),
        false => Err(Misread::Damaged),
    }
}

/// Puts a document's parts back together.
struct Joining<'a> {
    stored: &'a [u8],
    /// How much of `stored` is read.
    read: usize,
    /// As in `Whole`, of what is read.
    hashes: Vec<(Range<usize>, Hash)>,
    levels: u32,
    repeated: usize,
    most_repeated: usize,
    /// How many parts the one being read is inside.
    parts: usize,
}

/// The contents of the parts one part names, by hash, once read, and the levels in them (`Whole`):
/// borrowed from the stored bytes where nothing in them moved.
type Named<'a> = HashMap<Hash, (Rc<Cow<'a, [u8]>>, u32)>;

impl<'a> Joining<'a> {
    /// The next part's wire type, contents and hash.
    fn next_part(&mut self) -> Result<(Wire, &'a [u8], Hash), Misread> {
        let rest = &self.stored[self.read..];
        let mut reader = Reader::new(rest);
        let (key, wire, contents) = reader.raw_field()?;
        if key != Key::new(1) {
            return Err(Misread::Damaged);
        }
        let length = rest.len() - reader.remaining();
        let hash = Hash::of(&rest[..length]);
        self.hashes.push((self.read..self.read + length, hash));
        self.read += length;
        Ok((wire, contents, hash))
    }

    /// Notes a value that nests no other, of `wire` and `contents`.
    fn met(&mut self, wire: Wire, contents: &[u8]) {
        if wire != Wire::Packed {
            return;
        }
        let known = contents.split_first().is_some_and(|(number, bytes)| {
            Number::of(*number).is_some_and(|number| bytes.len().is_multiple_of(number.size()))
        });
        if !known {
            self.levels = u32::MAX;
        }
    }

    /// A value's contents with every part they name put back, `depth` levels down. Walks all of
    /// it, so what loads can be walked again.
    fn join(
        &mut self,
        wire: Wire,
        contents: &'a [u8],
        depth: usize,
        named: &mut Named<'a>,
    ) -> Result<Cow<'a, [u8]>, Misread> {
        if !wire.nests() {
            return Ok(Cow::Borrowed(contents));
        }
        if depth >= MAX_DEPTH as usize {
            return Err(Misread::Damaged);
        }
        self.levels = self.levels.max(depth as u32 + 1);
        // None while all read so far is as it was, as it is wherever nothing moved.
        let mut out: Option<Writer> = None;
        let copied = |read: usize| {
            let mut out = Writer::new();
            out.bytes(&contents[..read]);
            out
        };
        if wire == Wire::Message {
            let mut fields = Reader::new(contents);
            while !fields.is_empty() {
                let read = contents.len() - fields.remaining();
                let (key, wire, held) = fields.raw_field()?;
                let (found, whole) = match wire {
                    Wire::Parts => self.named(held, depth + 1, named)?,
                    _ => (wire, self.join(wire, held, depth + 1, named)?),
                };
                self.met(found, &whole);
                // A message of no fields is written as nothing (`Writer::raw_field`).
                let nothing = found == Wire::Message && whole.is_empty();
                if wire == Wire::Parts || nothing || matches!(whole, Cow::Owned(_)) {
                    out.get_or_insert_with(|| copied(read));
                }
                if let Some(out) = &mut out {
                    out.raw_field(key, found, &whole);
                }
            }
        } else {
            let Items {
                wire, count, bytes, ..
            } = Items::of(contents)?;
            if let Some(size) = wire.fixed_size() {
                return match count.checked_mul(size) == Some(bytes.len()) {
                    true => Ok(Cow::Borrowed(contents)),
                    false => Err(Misread::Damaged),
                };
            }
            let mut items = Reader::new(bytes);
            for _ in 0..count {
                let read = contents.len() - items.remaining();
                let item = items.raw_value(wire)?;
                match wire {
                    Wire::Parts => return Err(Misread::Damaged),
                    _ if wire.nests() => {
                        let item = self.join(wire, item, depth + 1, named)?;
                        if matches!(item, Cow::Owned(_)) {
                            out.get_or_insert_with(|| copied(read));
                        }
                        if let Some(out) = &mut out {
                            out.raw_value(wire, &item);
                        }
                    }
                    _ => self.met(wire, item),
                }
            }
            if !items.is_empty() {
                return Err(Misread::Damaged);
            }
        }
        Ok(match out {
            Some(out) => Cow::Owned(out.into_bytes()),
            None => Cow::Borrowed(contents),
        })
    }

    /// The value the parts `names` (a `Wire::Parts` value's contents) name hold together: its
    /// wire type and contents.
    fn named(
        &mut self,
        names: &[u8],
        depth: usize,
        named: &mut Named<'a>,
    ) -> Result<(Wire, Cow<'a, [u8]>), Misread> {
        let (&wire, hashes) = names.split_first().ok_or(Misread::Damaged)?;
        let wire = Wire::of(wire).ok_or(Misread::Newer)?;
        let hashes = hashes.chunks_exact(Hash::LEN);
        if !hashes.remainder().is_empty() {
            return Err(Misread::Damaged);
        }
        let mut parts = Vec::with_capacity(hashes.len());
        for hash in hashes {
            let hash = Hash::from_bytes(hash.try_into().map_err(|_| Misread::Damaged)?);
            parts.push(self.part(wire, hash, depth, named)?);
        }
        let whole = match (wire, parts.as_slice()) {
            (_, []) => return Err(Misread::Damaged),
            (_, [one]) => Cow::clone(one),
            (Wire::Bytes | Wire::Packed, parts) => Cow::Owned(
                parts
                    .iter()
                    .map(|part| &***part)
                    .collect::<Vec<_>>()
                    .concat(),
            ),
            (Wire::List, parts) => Cow::Owned(joined_list(parts)?),
            _ => return Err(Misread::Damaged),
        };
        Ok((wire, whole))
    }

    /// The contents of the part `hash` names, whole, of a value of wire type `wire`: the next
    /// one in the stream the first time, and the one read then if it is named again.
    fn part(
        &mut self,
        wire: Wire,
        hash: Hash,
        depth: usize,
        named: &mut Named<'a>,
    ) -> Result<Rc<Cow<'a, [u8]>>, Misread> {
        if let Some((held, levels)) = named.get(&hash) {
            self.levels = self.levels.max(levels.saturating_add(depth as u32));
            self.repeated = self.repeated.saturating_add(held.len());
            if self.repeated > self.most_repeated {
                return Err(Misread::Damaged);
            }
            return Ok(Rc::clone(held));
        }
        let (found, contents, own) = self.next_part()?;
        if own != hash || self.parts >= DEEPEST_PARTS {
            return Err(Misread::Damaged);
        }
        self.parts += 1;
        let before = std::mem::take(&mut self.levels);
        let mut inside = HashMap::new();
        let (found, contents) = match found {
            Wire::Parts => self.named(contents, depth, &mut inside)?,
            _ => (found, self.join(found, contents, depth, &mut inside)?),
        };
        self.parts -= 1;
        if found != wire {
            return Err(Misread::Damaged);
        }
        let contents = Rc::new(contents);
        let levels = match self.levels {
            u32::MAX => u32::MAX,
            levels => levels.saturating_sub(depth as u32),
        };
        self.levels = self.levels.max(before);
        named.insert(hash, (Rc::clone(&contents), levels));
        Ok(contents)
    }
}

/// The one list whose items are those of `parts`, each a list's contents.
fn joined_list(parts: &[Rc<Cow<'_, [u8]>>]) -> Result<Vec<u8>, Misread> {
    let lists: Vec<Items<'_>> = parts
        .iter()
        .map(|part| Items::of(part))
        .collect::<Result<_, _>>()?;
    let wire = lists.first().ok_or(Misread::Damaged)?.wire;
    if lists.iter().any(|list| list.wire != wire) {
        return Err(Misread::Damaged);
    }
    let count = lists
        .iter()
        .try_fold(0_usize, |count, list| count.checked_add(list.count));
    let mut joined = Writer::new();
    joined.list_header(wire, count.ok_or(Misread::Damaged)?);
    for list in lists {
        joined.bytes(list.bytes);
    }
    Ok(joined.into_bytes())
}

/// What a saved document's parts were saved as, by the hash of their bytes, so
/// a save can hand back those that didn't change. `hashes` are those reading it found (`Whole`).
pub(crate) fn saved(
    stored: &be_lib_parts::Stored,
    hashes: &[(Range<usize>, Hash)],
) -> HashMap<Hash, PartRef> {
    let mut saved = HashMap::new();
    let hash = |part: &LoadedPart| {
        let (range, start) = (part.range(), |at: &(Range<usize>, Hash)| at.0.start as u64);
        let found = hashes.binary_search_by_key(&range.start, start).ok();
        found
            .map(|at| &hashes[at])
            .filter(|(read, _)| read.end as u64 == range.end)
            .map_or_else(|| Hash::of(stored.bytes_of(part)), |(_, hash)| *hash)
    };
    if let Some(root) = &stored.root {
        learn(&hash, root, &mut saved);
    }
    saved
}

/// The parts a `Text` field of these bytes is saved in, in order (`shrink`): each one's range
/// of the bytes and its hash, which names it in `saved`. None for bytes short enough to stay in
/// the part that holds the field.
/// Chunked as the document's last split chunked the strings it holds (`Chunked`), so a text an
/// edit changed a little is chunked and hashed only around the edit.
pub(crate) fn text_parts(
    bytes: &[u8],
    chunked: &std::sync::Mutex<Chunked>,
) -> Vec<(std::ops::Range<usize>, Hash)> {
    if bytes.len() <= MAX {
        return Vec::new();
    }
    let mut chunked = chunked
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let chunks = chunked.chunk(Wire::Bytes, bytes);
    // Kept too, so searching a text no split chunked yet (one only loaded) chunks it once.
    if !chunked
        .strings
        .iter()
        .any(|held| held.wire == Wire::Bytes && held.bytes == bytes)
    {
        if chunked.strings.len() >= KEPT_STRINGS {
            chunked.strings.remove(0);
        }
        chunked.keep(Wire::Bytes, bytes.to_vec(), chunks.clone());
    }
    chunks
}

/// The most strings `text_parts` keeps chunked beside those the last split did.
const KEPT_STRINGS: usize = 8;

/// What a document's parts were saved as once a save of `vault_parts` wrote them as `parts`
/// say: as `saved` learns them on loading, keeping of `before` only the parts the save reused.
pub(crate) fn saved_as(
    parts: &[be_lib_parts::SavedPart],
    before: &HashMap<Hash, PartRef>,
) -> HashMap<Hash, PartRef> {
    use be_lib_parts::SavedPart;
    let mut saved = HashMap::new();
    let mut reused = HashSet::new();
    let mut parts = parts.iter().peekable();
    while let Some(part) = parts.next() {
        match *part {
            // A node's first part is its own bytes, which `store` hands back as the node.
            SavedPart::Node { part: node, .. } => {
                if let Some(SavedPart::Bytes { hash, .. }) = parts.peek() {
                    saved.insert(*hash, node);
                    parts.next();
                }
            }
            SavedPart::Bytes { hash, part } => {
                saved.insert(hash, part);
            }
            SavedPart::Reused(part) => {
                reused.insert(part);
            }
        }
    }
    for (hash, part) in before {
        if reused.contains(part) {
            saved.entry(*hash).or_insert(*part);
        }
    }
    saved
}

/// A part with children or references was saved as a node of its own bytes
/// then each child; one without, as its bytes.
fn learn(
    hash: &impl Fn(&LoadedPart) -> Hash,
    loaded: &LoadedPart,
    saved: &mut HashMap<Hash, PartRef>,
) {
    match loaded.reference {
        PartRef::Node(_) => {
            let Some((own, children)) = loaded.children.split_first() else {
                return;
            };
            if !own.children.is_empty() {
                return;
            }
            saved.insert(hash(own), loaded.reference);
            for child in children {
                learn(hash, child, saved);
            }
        }
        PartRef::Chunk(_) | PartRef::Chunks(_) => {
            saved.insert(hash(loaded), loaded.reference);
        }
    }
}
