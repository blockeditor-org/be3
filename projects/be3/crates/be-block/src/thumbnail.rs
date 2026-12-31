//! A block's thumbnail (projects/be3/guides/blocks/host.md): a picture of the block it lies under, as
//! that block's editor drew its preview view, kept so a folder looked at again needs no editor.
//! A blob, whose header says what the picture shows and whose payload is the picture as PNG.

use be_block_content::blob::{Blob, BlobKind, BlobOp};
use be_wasm_schema::Schema;
use uuid::Uuid;

/// The most pixels along a thumbnail's longer side: a Large icons tile at three pixels a point,
/// and a filmstrip's slide, are drawn from it without blurring.
pub const THUMBNAIL_PIXELS: u32 = 384;

/// The most bytes one commit of a thumbnail holds, which the server holds it to: a picture of
/// `THUMBNAIL_PIXELS` squared that does not compress at all, its header and commit, with room.
pub const MAX_THUMBNAIL_BYTES: u64 = 1024 * 1024;

/// What a thumbnail's picture shows: the content it was drawn from, and the editor that drew it.
/// A picture whose `source`, `nested` blocks and `app` are still the block's is current.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ThumbnailHeader {
    /// The hash of the manifest root of the commit it was drawn from: the content alone, so a
    /// rename, a define (the `THUMBNAIL` define itself included) or a settings change leaves it
    /// current.
    pub source: Vec<u8>,
    /// Each block whose own preview the picture shows inside it (a canvas's images), with the
    /// hash of that block's manifest root then.
    pub nested: Vec<NestedSource>,
    /// The manifest id of the app whose editor drew it.
    pub app: String,
    /// Whether it was drawn in a light theme: it has no background, so what is written in it is
    /// read on a page of the same alone.
    pub light: bool,
    pub width: u32,
    pub height: u32,
}

/// A block drawn inside a thumbnail's picture, and the content it was drawn from: none for one
/// that shows as its label alone.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct NestedSource {
    pub block: Uuid,
    pub source: Option<Vec<u8>>,
}

pub struct ThumbnailFile;

impl BlobKind for ThumbnailFile {
    const CONTENT_TYPE: Uuid = be_block_graph::THUMBNAIL_TYPE;

    type Header = ThumbnailHeader;

    fn name(_: &ThumbnailHeader) -> &str {
        ""
    }
}

/// A thumbnail's content: its header, and its picture as PNG.
pub type ThumbnailContent = Blob<ThumbnailFile>;

pub type ThumbnailOp = BlobOp<ThumbnailHeader>;
