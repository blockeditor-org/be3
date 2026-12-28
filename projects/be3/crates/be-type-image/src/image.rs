use be_wasm_schema::{Schema, Unknown};
use uuid::Uuid;

use be_block_content::blob::{Blob, BlobKind, BlobOp};
use be_block_content::plain::{extension, media_type_of};
use be_block_content::{BlockMetadata, THUMBHASH, Thumbhash};
use be_sdk_type_guest::BlobFile;

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ImageHeader {
    pub source_name: String,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    pub failure: Option<String>,
    pub thumbhash: Option<Vec<u8>>,
    #[schema(unknown)]
    pub rest: Unknown,
}

impl ImageHeader {
    pub fn size(&self) -> Option<(u32, u32)> {
        (self.width > 0 && self.height > 0).then_some((self.width, self.height))
    }
}

pub struct ImageFile;

impl BlobKind for ImageFile {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x696d_6167_652d_626c_6f63_6b2d_7479_7001);

    type Header = ImageHeader;

    fn name(header: &ImageHeader) -> &str {
        &header.source_name
    }

    fn describe(header: &ImageHeader, metadata: &mut BlockMetadata) {
        if let Some(((width, height), hash)) = header.size().zip(header.thumbhash.as_ref()) {
            metadata.insert(
                &THUMBHASH,
                &Thumbhash {
                    hash: hash.clone(),
                    width,
                    height,
                },
            );
        }
    }
}

pub type ImageContent = Blob<ImageFile>;

pub type ImageOp = BlobOp<ImageHeader>;

impl BlobFile for ImageFile {
    const FILE_EXTENSIONS: &'static [&'static str] = &[
        "bmp", "gif", "ico", "jpg", "jpeg", "png", "pnm", "tga", "tif", "tiff", "webp",
    ];
    const MIME_TYPES: &'static [&'static str] = &["image/*"];

    fn header(name: &str) -> ImageHeader {
        ImageHeader {
            source_name: name.to_owned(),
            media_type: media_type_of(name).to_owned(),
            ..ImageHeader::default()
        }
    }

    fn media_type(header: &ImageHeader) -> String {
        header.media_type.clone()
    }

    fn claims(name: &str, _: &[u8]) -> bool {
        Self::FILE_EXTENSIONS.contains(&extension(name).as_str())
    }
}
