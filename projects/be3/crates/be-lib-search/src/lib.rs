/*
A full-text index kept as bytes: the library the search index block type
(projects/be3/guides/blocks/host.md, "Search") writes and merges, and the host queries. It does no IO: every
part it reads comes through `Parts::read`, by part name and byte range, and
every part it writes comes back in `Written` or, for the segments a compaction
merges, goes out through a `PartsOut` a piece at a time, so the block type
keeps them as the block's parts and the host reads them with `read-part`.

The index is a small header (`Index`, a `Schema` type, checked with `Index::check` once
read) over immutable segments, one per batch, and a document table:

- A segment's parts are its term dictionary (sorted blocks of a few KiB, with
  each block's first term and highest document frequency in the header), its
  postings (blocks of
  128 documents with skip data and each block's highest term frequency and
  shortest field, for block-max pruning), its positions (apart, read only for
  phrases) and its documents (per local id: the document, its commit and field
  lengths). A segment's deletion bitmap is a part of its own, rewritten when a
  batch masks one of its documents.
- The document table, sorted by document and split into chunks named in the
  header, says per document the commit it was indexed at, the part its text
  came from and where its postings are. A removed document keeps a tombstone,
  so a merge of two indexes knows it was removed rather than never seen, and
  a block that left the tree keeps one in the header for the documents of it
  the index never saw.

Every part may come from another device, so nothing read is trusted: bytes
that are not what the index wrote are `Error::Corrupt`, never a panic or an
allocation larger than the bytes read.

The dictionary's top level is a sorted list rather than an fst: fst reads its
nodes by unchecked index, so a crafted part from another device could panic
the reader, and the list is validated whole when the header is decoded.

Segments, not one index rewritten in place: a batch adds parts without
touching the others, and two devices' batches merge as a union. Rejected for
now: tantivy, which wants a filesystem directory, threads and its own merge
policy, and whose segments the commit DAG cannot three-way merge.

Terms are a field byte (`NAME` or `BODY`) and the case-folded word. A query
matches documents holding every clause (a word, a prefix or a phrase) in their
name or body, ranked by BM25 over each field with names boosted, and by the
newer commit on equal scores.
*/

mod compact;
mod join;
mod merge;
mod query;
mod scan;
mod segment;
mod snippet;
mod table;
mod tokens;
mod varint;

use be_wasm_schema::Schema;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, btree_map},
    future::Future,
    ops::Range,
};

pub use query::{Clause, Hit, Query};
pub use snippet::Snippet;
pub use table::Table;
pub use tokens::{fold, terms};

/// A random id the caller picks for each batch, compaction or merge; the
/// parts it writes are named under it, so two devices never write the same
/// name.
pub type Id = [u8; 16];

/// A content hash, such as a commit id or the part a document's text came from.
pub type Hash = [u8; 32];

/// A document: a block and a key the block's type gives (empty for a block
/// that is one document).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Schema)]
#[schema(unfrozen)]
pub struct DocId {
    pub block: Vec<u8>,
    pub key: String,
}

/// The commit a document was indexed at. The later time is the newer, then
/// the larger id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Schema)]
#[schema(unfrozen)]
pub struct Commit {
    pub time: i64,
    pub id: Hash,
}

impl Commit {
    /// This commit as a reader whose clock allows times up to `latest` takes it: a time past
    /// that is not believed, and counts as the oldest. Any editor of a root may write its index
    /// and its blocks' commits, so a forged far-future time would otherwise win every
    /// comparison, and its document could never be updated again. Only a comparison key: an
    /// index stores the time as it was given, so a reader whose `latest` is too early never
    /// rewrites an honest one.
    pub fn believed(self, latest: i64) -> Self {
        match self.time > latest {
            true => Self {
                time: i64::MIN,
                ..self
            },
            false => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Schema)]
#[schema(unfrozen, closed)]
pub enum PartKind {
    Dictionary,
    Postings,
    Positions,
    Documents,
    /// The deletion bitmap of the segment with this id.
    Deletions(Id),
    /// A chunk of the document table.
    Table(u32),
}

/// The name of one of the index's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Schema)]
#[schema(unfrozen)]
pub struct PartName {
    /// The segment, or for deletions and table chunks the batch that wrote it.
    pub origin: Id,
    pub kind: PartKind,
}

impl PartName {
    pub fn to_bytes(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a part name encodes")
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        be_wasm_schema::decode(bytes).map_err(|error| Error::unread("part name", &error))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A part could not be read; the caller's message.
    Read(String),
    /// A part's bytes are not what the index wrote.
    Corrupt(&'static str),
    /// A newer build wrote a part another way: it is whole, and to be left as it is.
    Newer(&'static str),
    /// A part could not be written; the caller's message.
    Write(String),
}

impl Error {
    /// That a record in the index's `what` does not read.
    fn unread(what: &'static str, error: &be_wasm_schema::Error) -> Self {
        match error.is_newer() {
            true => Self::Newer(what),
            false => Self::Corrupt(what),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Read(message) => write!(f, "reading an index part: {message}"),
            Error::Corrupt(what) => write!(f, "the index's {what} is corrupt"),
            Error::Newer(what) => write!(f, "a newer version wrote the index's {what}"),
            Error::Write(message) => write!(f, "writing an index part: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// Where the index's parts are read from.
pub trait Parts {
    /// The bytes of `part` in `range`; an end past the part's end reads to
    /// its end. Boxed, as a future returned from a trait method in another crate must be
    /// (projects/be3/guides/type_modules.md, "The generator").
    fn read<'a>(
        &'a self,
        part: &'a PartName,
        range: Range<u64>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<u8>, Error>> + 'a>>;

    /// Lets the caller's other work go first when a change has held it up for long: asked
    /// between two pieces of the work a change does between its reads (`Rests`).
    fn rest(&self) -> std::pin::Pin<Box<dyn Future<Output = ()> + '_>>;
}

/// Counts what a change goes over, asking for a rest (`Parts::rest`) every so many.
#[derive(Default)]
pub(crate) struct Rests(u32);

impl Rests {
    /// The words or terms gone over between two rests.
    pub(crate) const EVERY: u32 = 256;

    pub(crate) async fn went_over_one(&mut self, parts: &impl Parts) {
        self.0 += 1;
        if self.0.is_multiple_of(Self::EVERY) {
            parts.rest().await;
        }
    }
}

/// Where a compaction writes the parts of the segments it merges, a piece at a time as it goes
/// (`Written::saved` names them), so no merge holds its output whole. Synchronous, as a writer
/// that seals each chunk as the bytes end it is. A compaction never reads back what it wrote:
/// a segment it merged is left for the next compaction to merge again.
pub trait PartsOut {
    /// Appends `bytes` to `part`, which this sink starts on its first write.
    fn write(&self, part: &PartName, bytes: &[u8]) -> Result<(), Error>;
    /// Ends `part`: what was written to it, nothing when nothing was, is the part.
    fn finish(&self, part: &PartName) -> Result<(), Error>;
}

/// Parts held in memory, as a test or a type module that loaded them has; a sink
/// (`PartsOut`) for callers that hold every part anyway.
#[derive(Debug, Default)]
pub struct MemoryParts {
    pub parts: RefCell<HashMap<PartName, Vec<u8>>>,
    writing: RefCell<HashMap<PartName, Vec<u8>>>,
}

impl MemoryParts {
    pub fn insert(&self, written: &Written) {
        let mut parts = self.parts.borrow_mut();
        for (name, bytes) in &written.added {
            parts.insert(*name, bytes.clone());
        }
    }
}

impl Parts for MemoryParts {
    fn read<'a>(
        &'a self,
        part: &'a PartName,
        range: Range<u64>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<u8>, Error>> + 'a>> {
        Box::pin(async move {
            let parts = self.parts.borrow();
            let bytes = parts
                .get(part)
                .ok_or_else(|| Error::Read(format!("no part {part:?}")))?;
            let end = (range.end.min(bytes.len() as u64)) as usize;
            let start = (range.start as usize).min(end);
            Ok(bytes[start..end].to_vec())
        })
    }

    fn rest(&self) -> std::pin::Pin<Box<dyn Future<Output = ()> + '_>> {
        Box::pin(std::future::ready(()))
    }
}

impl PartsOut for MemoryParts {
    fn write(&self, part: &PartName, bytes: &[u8]) -> Result<(), Error> {
        self.writing
            .borrow_mut()
            .entry(*part)
            .or_default()
            .extend_from_slice(bytes);
        Ok(())
    }

    fn finish(&self, part: &PartName) -> Result<(), Error> {
        let bytes = self.writing.borrow_mut().remove(part).unwrap_or_default();
        self.parts.borrow_mut().insert(*part, bytes);
        Ok(())
    }
}

/// What a change to the index wrote: parts to add, and parts the new header
/// no longer names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub added: Vec<(PartName, Vec<u8>)>,
    /// Parts written through the compaction's sink (`PartsOut`), which holds them.
    pub saved: Vec<PartName>,
    pub dropped: Vec<PartName>,
    /// Documents whose text the index does not hold for their newest
    /// commit (a `Put` without text it had nothing for, or a merge that
    /// lost it): ask their type for it again.
    pub needs_text: Vec<DocId>,
}

/// The searchable fields of a document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub name: String,
    pub body: String,
}

impl Text {
    /// SHA-256 of the name's length, the name and the body.
    pub fn digest(&self) -> Hash {
        use sha2::Digest;
        let mut hasher = sha2::Sha256::new();
        hasher.update((self.name.len() as u64).to_le_bytes());
        hasher.update(self.name.as_bytes());
        hasher.update(self.body.as_bytes());
        hasher.finalize().into()
    }
}

/// A document indexed at a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Put {
    pub doc: DocId,
    pub commit: Commit,
    pub source: Option<Hash>,
    /// None when its text is unchanged since it was indexed (its source was
    /// in `search-text`'s `indexed`): only its commit moves. With nothing
    /// indexed for it from that same source, it comes back in
    /// `Written::needs_text`.
    pub text: Option<Text>,
    /// Its text is all a device could read of it, not its type's (the block's name, where no
    /// module for its type runs): a put of the same commit that is not partial replaces it.
    pub partial: bool,
}

/// One batch of changes, which adds at most one segment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Batch {
    pub put: Vec<Put>,
    /// Documents gone at a commit (a block's type no longer answers the key).
    pub removed: Vec<(DocId, Commit)>,
    /// Blocks that left the tree, every document of each.
    pub removed_blocks: Vec<(Vec<u8>, Commit)>,
    /// The sequence of changes (`Query::Tree`) the index has now seen every change up to.
    pub watermark: Option<u64>,
    /// When the writing device applies it, on its own clock (milliseconds): a block it removes
    /// is remembered from then (`Index::forget_before`), whatever its commit's author's clock
    /// said.
    pub at: i64,
}

/// A document table entry: what the index holds for a document.
#[derive(Clone, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct Entry {
    pub doc: DocId,
    /// The newest commit the index has seen the document at.
    pub commit: Commit,
    /// The commit whose text its postings hold: `commit`, or older when a
    /// `Put` without text moved only `commit`.
    pub indexed: Commit,
    pub source: Option<Hash>,
    /// The digest of the text its postings hold (`Text::digest`), so a put of the same text
    /// moves only its commit and source. None for a removed document.
    pub digest: Option<Hash>,
    /// None for a removed document.
    place: Option<Place>,
    /// Its text came from a partial put (`Put::partial`): a full put at the same commit
    /// replaces it, here and in a merge.
    pub partial: bool,
}

impl Entry {
    pub fn is_removed(&self) -> bool {
        self.place.is_none()
    }

    fn tombstone(doc: DocId, commit: Commit) -> Self {
        Self {
            doc,
            commit,
            indexed: commit,
            source: None,
            digest: None,
            place: None,
            partial: false,
        }
    }

    /// Whether `change` replaces this entry: it is newer, or a full put of the commit this
    /// entry holds partially.
    fn replaced_by(&self, change: &Change, latest: i64) -> bool {
        let (held, by) = (
            self.commit.believed(latest),
            change.commit().believed(latest),
        );
        held < by
            || held == by && self.partial && matches!(change, Change::Put(put) if !put.partial)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Schema)]
#[schema(unfrozen)]
struct Place {
    segment: Id,
    local: u32,
}

const NAME: u8 = 0;
const BODY: u8 = 1;

/// A segment compaction replaced, kept so a merge with an index that still
/// has it does not bring it back, until `Index::forget_before` passes `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
struct Retired {
    id: Id,
    /// When it was retired, in milliseconds.
    at: i64,
}

/// A block that left the tree, masking its documents at older commits,
/// those the index never saw too, until `Index::forget_before` passes `at`.
#[derive(Clone, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
struct RemovedBlock {
    block: Vec<u8>,
    commit: Commit,
    /// When it was recorded: its removal's commit time, in milliseconds.
    at: i64,
}

/// The header of an index: its segments, its document table's chunks and its
/// watermark.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Index {
    watermark: u64,
    segments: Vec<segment::Meta>,
    retired: Vec<Retired>,
    removed_blocks: Vec<RemovedBlock>,
    table: Vec<table::ChunkRef>,
}

impl Index {
    /// Whether one read from bytes is what a batch, a compaction or a merge leaves.
    pub fn check(&self) -> Result<(), Error> {
        for segment in &self.segments {
            segment.check()?;
        }
        if !self
            .table
            .windows(2)
            .all(|pair| pair[0].first < pair[1].first)
        {
            return Err(Error::Corrupt("table chunk list"));
        }
        Ok(())
    }

    pub fn watermark(&self) -> u64 {
        self.watermark
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// How many retired segments and removed blocks the header remembers
    /// (`forget_before` forgets them).
    pub fn remembered(&self) -> usize {
        self.retired.len() + self.removed_blocks.len()
    }

    /// Forgets retired segments and removed blocks recorded before `time`
    /// (milliseconds), once no index that predates them can still be merged
    /// in: the index block's history retention says when.
    pub fn forget_before(&mut self, time: i64) {
        self.retired.retain(|retired| retired.at >= time);
        self.removed_blocks.retain(|removed| removed.at >= time);
    }

    /// Every part the header names, the header aside.
    pub fn parts(&self) -> Vec<PartName> {
        let mut names = Vec::new();
        for segment in &self.segments {
            names.extend(segment.parts());
        }
        names.extend(self.table.iter().map(|chunk| chunk.part));
        names
    }

    /// The table entry of a document.
    pub async fn entry(&self, parts: &impl Parts, doc: &DocId) -> Result<Option<Entry>, Error> {
        let mut table = table::Edit::new(&self.table);
        Ok(table.get(parts, doc).await?.cloned())
    }

    /// Its table, to look for entries in (`Table::entries_of`).
    pub fn table(&self) -> Table {
        Table::new(&self.table)
    }

    /// The commit a block was last removed from the index at, if it was: the newest as believed
    /// (`Commit::believed`), with its time as stored.
    pub fn removed_at(&self, block: &[u8], latest: i64) -> Option<Commit> {
        self.removed_blocks
            .iter()
            .filter(|removed| removed.block == block)
            .map(|removed| removed.commit)
            .max_by_key(|commit| commit.believed(latest))
    }

    fn block_removed_at(&self, block: &[u8], latest: i64) -> Option<Commit> {
        self.removed_blocks
            .iter()
            .filter(|removed| removed.block == block)
            .map(|removed| removed.commit.believed(latest))
            .max()
    }

    /// Applies a batch: a new segment for the documents with new text, the
    /// table chunks they change and the deletion bitmaps of what they mask.
    /// Commit times past `latest` are not believed (`Commit::believed`).
    pub async fn apply(
        &mut self,
        parts: &impl Parts,
        origin: Id,
        batch: Batch,
        latest: i64,
    ) -> Result<Written, Error> {
        let mut written = Written::default();
        let mut table = table::Edit::new(&self.table);
        let mut masks: Vec<Place> = Vec::new();
        // Commits are compared as believed and stored as they are, so a reader whose clock is
        // behind never rewrites an honest time.
        for (block, commit) in batch.removed_blocks {
            if self
                .block_removed_at(&block, latest)
                .is_some_and(|known| known >= commit.believed(latest))
            {
                continue;
            }
            self.removed_blocks.retain(|removed| removed.block != block);
            self.removed_blocks.push(RemovedBlock {
                block: block.clone(),
                commit,
                at: commit.time.max(batch.at),
            });
            for entry in table.entries_of(parts, &block).await? {
                if entry.commit.believed(latest) < commit.believed(latest) {
                    masks.extend(entry.place);
                    table.put(Entry::tombstone(entry.doc, commit));
                }
            }
        }
        let mut newest: BTreeMap<DocId, Change> = BTreeMap::new();
        let puts = batch
            .put
            .into_iter()
            .map(|put| (put.doc.clone(), Change::Put(put)));
        let removals = batch
            .removed
            .into_iter()
            .map(|(doc, commit)| (doc, Change::Remove(commit)));
        for (doc, change) in puts.chain(removals) {
            match newest.entry(doc) {
                btree_map::Entry::Vacant(entry) => {
                    entry.insert(change);
                }
                btree_map::Entry::Occupied(mut entry) => entry.get_mut().newest(change, latest),
            }
        }
        let mut fresh = Vec::new();
        for (doc, change) in newest {
            if self
                .block_removed_at(&doc.block, latest)
                .is_some_and(|removed| removed >= change.commit().believed(latest))
            {
                continue;
            }
            let old = table.get(parts, &doc).await?.cloned();
            if old
                .as_ref()
                .is_some_and(|old| !old.replaced_by(&change, latest))
            {
                continue;
            }
            let old_place = old.as_ref().and_then(|old| old.place);
            let digest = match &change {
                Change::Put(Put { text, .. }) => text.as_ref().map(Text::digest),
                Change::Remove(_) => None,
            };
            if digest.is_some() {
                parts.rest().await;
            }
            match change {
                Change::Remove(commit) => {
                    masks.extend(old_place);
                    table.put(Entry::tombstone(doc, commit));
                }
                // Text the index already holds for it: only its commit and source move.
                Change::Put(Put {
                    text: Some(_),
                    commit,
                    source,
                    partial,
                    ..
                }) if old
                    .as_ref()
                    .is_some_and(|old| !old.is_removed() && old.digest == digest) =>
                {
                    if let Some(mut entry) = old {
                        entry.commit = commit;
                        entry.source = source;
                        entry.partial = partial;
                        table.put(entry);
                    }
                }
                Change::Put(Put {
                    text: Some(text),
                    commit,
                    source,
                    partial,
                    ..
                }) => {
                    masks.extend(old_place);
                    fresh.push((doc, commit, source, text, digest, partial));
                }
                Change::Put(Put {
                    text: None,
                    commit,
                    source,
                    ..
                }) => match old {
                    // Only text from the same part: one put without text names the part
                    // whose text it says the index holds.
                    Some(mut entry)
                        if !entry.is_removed() && source.is_some() && entry.source == source =>
                    {
                        entry.commit = commit;
                        table.put(entry);
                    }
                    _ => written.needs_text.push(doc),
                },
            }
        }
        if !fresh.is_empty() {
            let (meta, segment_parts, places) = segment::build_from_text(
                parts,
                origin,
                fresh
                    .iter()
                    .map(|(doc, commit, _, text, _, _)| (doc, *commit, text)),
            )
            .await;
            for ((doc, commit, source, _, digest, partial), local) in fresh.into_iter().zip(places)
            {
                table.put(Entry {
                    doc,
                    commit,
                    indexed: commit,
                    source,
                    digest,
                    place: Some(Place {
                        segment: origin,
                        local,
                    }),
                    partial,
                });
            }
            written.added.extend(segment_parts);
            self.segments.push(meta);
        }
        self.mask(parts, origin, &masks, &[], &mut written).await?;
        self.table = table.finish(origin, &mut written);
        if let Some(watermark) = batch.watermark {
            self.watermark = watermark;
        }
        Ok(written)
    }

    /// Sets the deletion bits of `set` and clears those of `clear`, rewriting
    /// each bitmap that changes.
    async fn mask(
        &mut self,
        parts: &impl Parts,
        origin: Id,
        set: &[Place],
        clear: &[Place],
        written: &mut Written,
    ) -> Result<(), Error> {
        for segment in &mut self.segments {
            let of = |places: &[Place]| -> Vec<u32> {
                places
                    .iter()
                    .filter(|place| place.segment == segment.id)
                    .map(|place| place.local)
                    .collect()
            };
            let (set, clear) = (of(set), of(clear));
            if set.is_empty() && clear.is_empty() {
                continue;
            }
            let mut bits = segment.deletions(parts).await?;
            let before = bits.clone();
            segment.change_bits(&mut bits, &set, &clear);
            if bits != before {
                segment.set_deletions(origin, bits, written);
            }
        }
        Ok(())
    }
}

/// The newest change a batch makes to one document.
enum Change {
    Put(Put),
    Remove(Commit),
}

impl Change {
    fn commit(&self) -> Commit {
        match self {
            Change::Put(put) => put.commit,
            Change::Remove(commit) => *commit,
        }
    }

    /// Keeps the newer change, and of two at one commit a full put over a partial one.
    fn newest(&mut self, other: Change, latest: i64) {
        let partial = |change: &Change| matches!(change, Change::Put(put) if put.partial);
        let (held, by) = (
            self.commit().believed(latest),
            other.commit().believed(latest),
        );
        if by > held || by == held && partial(self) && !partial(&other) {
            *self = other;
        }
    }
}

#[cfg(test)]
mod tests;
