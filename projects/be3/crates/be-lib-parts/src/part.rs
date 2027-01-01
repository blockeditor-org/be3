use std::{borrow::Cow, ops::Range};

use uuid::Uuid;

use crate::Hash;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct ChunkRef {
    pub hash: Hash,
    /// Its bytes' length as content has them, whatever it is sealed as.
    pub length: u32,
}

/// A sealed `Node` and the length of the bytes under it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct NodeRef {
    pub hash: Hash,
    pub length: u64,
}

/// A saved part of a block's stored form, as a manifest names it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, closed)]
pub enum PartRef {
    /// A part's bytes in one chunk.
    Chunk(ChunkRef),
    /// A part's bytes split over several chunks: a node of `Chunk` and `Chunks` refs the vault
    /// grouped, which a reader sees as one part.
    Chunks(NodeRef),
    /// A part with child parts: a node of the children's refs, in order.
    Node(NodeRef),
}

impl PartRef {
    pub const fn hash(self) -> Hash {
        match self {
            Self::Chunk(chunk) => chunk.hash,
            Self::Chunks(node) | Self::Node(node) => node.hash,
        }
    }

    pub const fn length(self) -> u64 {
        match self {
            Self::Chunk(chunk) => chunk.length as u64,
            Self::Chunks(node) | Self::Node(node) => node.length,
        }
    }

    pub const fn node(self) -> Option<NodeRef> {
        match self {
            Self::Chunk(_) => None,
            Self::Chunks(node) | Self::Node(node) => Some(node),
        }
    }
}

/// A block's stored form as content hands it to be saved: a tree whose leaves, in order, are
/// the stored bytes. `BlockContent::parts` returns one; by default it is one `Bytes` holding
/// `encode()`.
///
/// Each `Bytes` is sealed on its own, split by the vault's chunker when it is larger than the
/// chunker's minimum, so an edit to one part re-uploads only that part. `Reused` names a part
/// of the head the content was loaded from, which is kept as it was without sealing it again,
/// unless it was sealed under another data key (a rotation): then the vault seals its objects
/// again under the write's key. `Node` groups parts, and becomes a node of
/// the manifest tree, so a commit's new nodes are the ones on the path to what changed. Keep a
/// `Node`'s children few (dozens, not thousands): every change to one of them writes the node
/// again. Empty parts are left out.
///
/// A `Node`'s `references` are the blocks its own bytes reference (not its children's, which
/// say their own). A commit references what `BlockContent::references` returns and then
/// every node's references in tree order, so content that loads or re-encodes only some parts
/// keeps the references of the parts it reuses (projects/be3/guides/blocks/content_types.md, "Parts").
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Part<'a> {
    Bytes(Cow<'a, [u8]>),
    Reused(PartRef),
    Node {
        parts: Vec<Part<'a>>,
        references: Vec<Uuid>,
    },
}

impl<'a> Part<'a> {
    /// A node of `parts` that references nothing itself.
    pub const fn node(parts: Vec<Part<'a>>) -> Self {
        Self::Node {
            parts,
            references: Vec::new(),
        }
    }
}

impl Part<'_> {
    pub fn length(&self) -> u64 {
        match self {
            Self::Bytes(bytes) => bytes.len() as u64,
            Self::Reused(part) => part.length(),
            Self::Node { parts, .. } => parts.iter().map(Part::length).sum(),
        }
    }

    /// The same tree holding its own bytes.
    pub fn into_owned(self) -> Part<'static> {
        match self {
            Self::Bytes(bytes) => Part::Bytes(Cow::Owned(bytes.into_owned())),
            Self::Reused(part) => Part::Reused(part),
            Self::Node { parts, references } => Part::Node {
                parts: parts.into_iter().map(Part::into_owned).collect(),
                references,
            },
        }
    }

    /// The stored form this tree describes, for a part that holds no `Reused` part.
    pub fn flatten(&self) -> Option<Vec<u8>> {
        let mut bytes = Vec::with_capacity(usize::try_from(self.length()).unwrap_or(0));
        self.flatten_into(&mut bytes).then_some(bytes)
    }

    fn flatten_into(&self, bytes: &mut Vec<u8>) -> bool {
        match self {
            Self::Bytes(held) => {
                bytes.extend_from_slice(held);
                true
            }
            Self::Reused(_) => false,
            Self::Node { parts, .. } => parts.iter().all(|part| part.flatten_into(bytes)),
        }
    }
}

impl Part<'_> {
    /// What each part of this tree was saved as, in pre-order, read from `outline`, the tree of
    /// the commit written of it (`Vault::outline`): none when the two differ. A content that
    /// hears it after a save (`BlockContent::saved`) hands those parts back as `Reused` next
    /// time, so a save after an edit seals and sends only what changed. Empty parts, which the
    /// vault leaves out, are left out here too.
    pub fn saved_as(&self, outline: &LoadedPart) -> Option<Vec<SavedPart>> {
        let mut saved = Vec::new();
        self.saved_into(outline, &mut saved).then_some(saved)
    }

    fn saved_into(&self, outline: &LoadedPart, saved: &mut Vec<SavedPart>) -> bool {
        match self {
            Self::Bytes(bytes) => {
                saved.push(SavedPart::Bytes {
                    hash: Hash::of(bytes),
                    part: outline.reference,
                });
                outline.children.is_empty()
            }
            Self::Reused(part) => {
                saved.push(SavedPart::Reused(*part));
                *part == outline.reference
            }
            Self::Node { parts, .. } => {
                let parts: Vec<&Part<'_>> = parts.iter().filter(|part| part.length() > 0).collect();
                saved.push(SavedPart::Node {
                    part: outline.reference,
                    parts: u32::try_from(parts.len()).unwrap_or(u32::MAX),
                });
                parts.len() == outline.children.len()
                    && parts
                        .iter()
                        .zip(&outline.children)
                        .all(|(part, outline)| part.saved_into(outline, saved))
            }
        }
    }
}

/// What one part of a saved `Part` tree was saved as, in the tree's pre-order (`Part::saved_as`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum SavedPart {
    /// `Part::Bytes` of this hash (`Hash::of` its bytes).
    Bytes {
        hash: Hash,
        part: PartRef,
    },
    /// `Part::Node`, whose `parts` children follow.
    Node {
        part: PartRef,
        parts: u32,
    },
    Reused(PartRef),
}

impl<'a> From<&'a [u8]> for Part<'a> {
    fn from(bytes: &'a [u8]) -> Self {
        Self::Bytes(Cow::Borrowed(bytes))
    }
}

impl<'a> From<&'a Vec<u8>> for Part<'a> {
    fn from(bytes: &'a Vec<u8>) -> Self {
        Self::Bytes(Cow::Borrowed(bytes))
    }
}

impl From<Vec<u8>> for Part<'_> {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(Cow::Owned(bytes))
    }
}

impl<'a, const N: usize> From<&'a [u8; N]> for Part<'a> {
    fn from(bytes: &'a [u8; N]) -> Self {
        Self::Bytes(Cow::Borrowed(bytes))
    }
}

/// A saved part as a reader loaded it: where its bytes are in the stored form, and its child
/// parts in the shape the content wrote them (`PartRef::Node`). A part whose bytes the vault
/// split over chunks is one part with no children. `references` are the node's own
/// (`Part::Node`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedPart {
    pub reference: PartRef,
    pub start: u64,
    pub children: Vec<LoadedPart>,
    pub references: Vec<Uuid>,
}

impl LoadedPart {
    pub fn range(&self) -> Range<u64> {
        self.start..self.start + self.reference.length()
    }

    /// Where the first child part ends, or this part when it has none: what a replica that
    /// loads only the first part reads.
    pub fn first_end(&self) -> u64 {
        match self.children.first() {
            Some(first) => first.range().end,
            None => self.range().end,
        }
    }
}

/// A block's stored form as read from a manifest: the bytes `BlockContent::decode` reads, and
/// the parts they were saved in, so content can hand unchanged ones back as `Part::Reused`.
/// Content whose first part is the head of a payload gets only that part in `bytes`
/// (`Stored::is_head`); `holds` says which parts it has.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Stored {
    pub bytes: Vec<u8>,
    pub root: Option<LoadedPart>,
}

impl Stored {
    /// Stored bytes with no saved parts behind them, as content is before its first save.
    pub fn unsaved(bytes: Vec<u8>) -> Self {
        Self { bytes, root: None }
    }

    /// Whether `bytes` holds all of `part`.
    pub fn holds(&self, part: &LoadedPart) -> bool {
        part.range().end <= self.bytes.len() as u64
    }

    /// The whole stored form's length, which `bytes` may hold only the start of.
    pub fn length(&self) -> u64 {
        self.root
            .as_ref()
            .map_or(self.bytes.len() as u64, |root| root.reference.length())
    }

    /// Whether `bytes` is all of the stored form.
    pub fn is_whole(&self) -> bool {
        self.bytes.len() as u64 == self.length()
    }

    /// Whether `bytes`, the start of a stored form, is all of it that a replica loads: a message
    /// that says it goes on with a payload it holds no more of (`be_wasm_schema::encode_head`),
    /// which is left in the store and read a range at a time
    /// (projects/be3/guides/blocks/apps.md, "Reading a range"). The content says so itself, so
    /// one type may keep some of its blocks each way.
    pub fn is_head(bytes: &[u8]) -> bool {
        be_wasm_schema::payload_range(bytes).is_some_and(|payload| payload.end > bytes.len() as u64)
    }

    pub fn bytes_of(&self, part: &LoadedPart) -> &[u8] {
        let range = part.range();
        let start = usize::try_from(range.start).unwrap_or(usize::MAX);
        let end = usize::try_from(range.end).unwrap_or(usize::MAX);
        self.bytes.get(start..end).unwrap_or_default()
    }
}
