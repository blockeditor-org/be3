use be_wasm_schema::{Schema, Unknown};
use uuid::Uuid;

use be_block_content::blob::{Blob, BlobKind};

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct FileHeader {
    pub source_name: String,
    pub media_type: String,
    #[schema(unknown)]
    pub rest: Unknown,
}

pub struct AnyFile;

impl BlobKind for AnyFile {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6669_6c65_2d62_6c6f_636b_2d74_7970_0001);

    type Header = FileHeader;

    fn name(header: &FileHeader) -> &str {
        &header.source_name
    }
}

pub type FileContent = Blob<AnyFile>;
