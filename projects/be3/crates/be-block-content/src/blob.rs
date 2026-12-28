use std::{fmt::Debug, ops::Range};

use be_block_commit::MergeResult;
use be_wasm_schema::{Decode, Descriptor, Encode, Schema};
use uuid::Uuid;

use crate::{
    BlockContent, BlockMetadata, ContentError, LiveEdit, Loads, Merge, Part, PartRef, Stored,
};

pub trait BlobKind: Send + Sync + 'static {
    const CONTENT_TYPE: Uuid;

    /// Edited whole (`BlobOp::SetHeader`), so it keeps what a newer build put in it that this one
    /// does not know: a `#[schema(unknown)]` field.
    type Header: Clone
        + Debug
        + Default
        + PartialEq
        + Encode
        + for<'a> Decode<'a>
        + Send
        + Sync
        + 'static;

    fn name(header: &Self::Header) -> &str;

    fn describe(header: &Self::Header, metadata: &mut BlockMetadata) {
        let _ = (header, metadata);
    }
}

/// Stored as a message of two fields, the header and the payload, and saved as two parts, what comes
/// before the payload (`be_wasm_schema::encode_head`) and the payload, so a header change seals and
/// uploads only the header, and a reader that loads the first part knows where the payload is. Never
/// a third field, which would come after the payload: what is added goes in the header. A blob
/// loaded with `from_stored` hands its payload back as `Part::Reused`.
pub struct Blob<K: BlobKind> {
    header: K::Header,
    data: Vec<u8>,
    saved: Option<PartRef>,
    /// The payload's, loaded or not.
    length: u64,
    /// Where the payload starts in the stored form this blob was decoded from, while its header
    /// is the one decoded: `payload_range` then reads it rather than encoding the header again.
    stored_start: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum BlobOp<H> {
    SetHeader(H),
}

impl<K: BlobKind> Blob<K> {
    pub fn new(header: K::Header, data: Vec<u8>) -> Self {
        Self {
            header,
            length: data.len() as u64,
            data,
            saved: None,
            stored_start: None,
        }
    }

    /// A blob whose payload is the part `payload`, already in the store and not loaded: a file
    /// its host streamed there (a dropped file), which content made of it reuses as it is
    /// (`Part::Reused`) rather than carrying its bytes.
    pub fn stored(header: K::Header, payload: PartRef) -> Self {
        Self {
            saved: Some(payload),
            length: payload.length(),
            ..Self::new(header, Vec::new())
        }
    }

    pub const fn header(&self) -> &K::Header {
        &self.header
    }

    /// The payload, empty while it is not loaded (`is_loaded`).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// False for a blob a replica loaded, which holds only its header: its payload stays in
    /// the store, and editors read it by range (`ContentProjection::payload` in be-sdk-beui).
    pub const fn is_loaded(&self) -> bool {
        self.data.len() as u64 == self.length
    }

    /// Where the payload is in the stored form: what a reader of a blob loaded without it reads,
    /// of the store or of its replica, whose content has the same header.
    pub fn payload_range(&self) -> Range<u64> {
        let start = self
            .stored_start
            .unwrap_or_else(|| self.head().len() as u64);
        start..start.saturating_add(self.length)
    }

    /// The stored form up to the payload.
    fn head(&self) -> Vec<u8> {
        be_wasm_schema::encode_head(&self.header, self.length).expect("a header encodes")
    }

    pub const fn payload_length(&self) -> u64 {
        self.length
    }

    pub fn set_header(&mut self, header: K::Header) {
        self.header = header;
        self.stored_start = None;
    }
}

impl<K: BlobKind> Clone for Blob<K> {
    fn clone(&self) -> Self {
        Self {
            header: self.header.clone(),
            data: self.data.clone(),
            saved: self.saved,
            length: self.length,
            stored_start: self.stored_start,
        }
    }
}

impl<K: BlobKind> Default for Blob<K> {
    fn default() -> Self {
        Self::new(K::Header::default(), Vec::new())
    }
}

impl<K: BlobKind> PartialEq for Blob<K> {
    fn eq(&self, other: &Self) -> bool {
        self.header == other.header
            && self.length == other.length
            && self.data == other.data
            && (self.is_loaded() || self.saved == other.saved)
    }
}

impl<K: BlobKind> Eq for Blob<K> where K::Header: Eq {}

impl<K: BlobKind> Debug for Blob<K> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Blob")
            .field("header", &self.header)
            .field("bytes", &self.length)
            .finish()
    }
}

impl<K: BlobKind> BlockContent for Blob<K> {
    const CONTENT_TYPE: Uuid = K::CONTENT_TYPE;

    const FROZEN: bool = <K::Header as Encode>::FROZEN;

    const LOADS: Loads = Loads::FirstPart;

    fn schema() -> String {
        format!("blob {}", Descriptor::of::<K::Header>())
    }

    fn encode(&self) -> Vec<u8> {
        let mut bytes = self.head();
        bytes.extend_from_slice(&self.data);
        bytes
    }

    fn decode(bytes: &[u8]) -> Result<Self, ContentError> {
        const {
            assert!(
                !K::Header::GROWS,
                "a blob whose header does not read is refused whole"
            )
        }
        let (header, payload) = be_wasm_schema::decode_head(bytes)
            .map_err(|error| ContentError::of("header", crate::Misread::of(&error)))?;
        let data = &bytes[payload.start as usize..];
        let length = payload.end - payload.start;
        // All of the payload, or none, left in the store.
        if !data.is_empty() && data.len() as u64 != length {
            return Err(ContentError::Malformed("payload length"));
        }
        Ok(Self {
            stored_start: Some(payload.start),
            length,
            ..Self::new(header, data.to_vec())
        })
    }

    fn parts(&self) -> Part<'_> {
        let payload = match self.saved {
            Some(saved) => Part::Reused(saved),
            None => Part::from(self.data.as_slice()),
        };
        Part::node(vec![Part::from(self.head()), payload])
    }

    fn from_stored(stored: &Stored) -> Result<Self, ContentError> {
        let mut blob = Self::decode(&stored.bytes)?;
        let range = blob.payload_range();
        let payload = (stored.root)
            .as_ref()
            .filter(|root| root.children.len() == 2)
            .map(|root| &root.children[1])
            .filter(|payload| payload.range() == range);
        blob.saved = payload.map(|payload| payload.reference);
        // Saved again it would hold nothing where its payload was.
        if blob.saved.is_none() && !blob.is_loaded() {
            return Err(ContentError::Malformed("payload length"));
        }
        Ok(blob)
    }

    fn name(&self) -> Option<String> {
        let name = K::name(&self.header).trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    fn describe(&self, metadata: &mut BlockMetadata) {
        K::describe(&self.header, metadata);
    }
}

impl<K: BlobKind> LiveEdit for Blob<K> {
    type Op = BlobOp<K::Header>;

    crate::names_no_positions!();

    crate::locks_nothing!();

    fn apply(&mut self, operation: &Self::Op) {
        match operation {
            BlobOp::SetHeader(header) => {
                self.header.clone_from(header);
                self.stored_start = None;
            }
        }
    }
}

impl<K: BlobKind> Merge for Blob<K> {
    fn merge3(base: &Self, ours: &Self, theirs: &Self) -> MergeResult<Self> {
        if ours == theirs || theirs == base {
            return MergeResult::Clean(ours.clone());
        }
        if ours == base {
            return MergeResult::Clean(theirs.clone());
        }
        MergeResult::Conflicted {
            value: ours.clone(),
            conflicts: 1,
        }
    }
}
