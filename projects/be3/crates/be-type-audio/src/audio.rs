use be_wasm_schema::{Schema, Unknown};
use uuid::Uuid;

use be_block_content::blob::{Blob, BlobKind};
use be_block_content::plain::{extension, media_type_of};
use be_sdk_type_guest::BlobFile;

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct AudioHeader {
    pub source_name: String,
    pub media_type: String,
    #[schema(unknown)]
    pub rest: Unknown,
}

pub struct AudioFile;

impl BlobKind for AudioFile {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6175_6469_6f2d_626c_6f63_6b2d_7479_7001);

    type Header = AudioHeader;

    fn name(header: &AudioHeader) -> &str {
        &header.source_name
    }
}

pub type AudioContent = Blob<AudioFile>;

impl BlobFile for AudioFile {
    const FILE_EXTENSIONS: &'static [&'static str] = &["mp3", "wav", "ogg", "oga", "flac", "m4a"];
    const MIME_TYPES: &'static [&'static str] = &["audio/*"];

    /// Its media type by its extension; one with none of its extensions is taken as MP3, the
    /// commonest.
    fn header(name: &str) -> AudioHeader {
        let media_type = match Self::FILE_EXTENSIONS.contains(&extension(name).as_str()) {
            true => media_type_of(name),
            false => "audio/mpeg",
        };
        AudioHeader {
            source_name: name.to_owned(),
            media_type: media_type.to_owned(),
            ..AudioHeader::default()
        }
    }

    fn media_type(header: &AudioHeader) -> String {
        header.media_type.clone()
    }

    /// By how the file begins, whatever it is called. An MP3 may begin with anything before its first
    /// frame, and an MP4 with sound alone like one with a picture, so those go by the name too.
    fn claims(name: &str, first: &[u8]) -> bool {
        match first {
            [b'R', b'I', b'F', b'F', _, _, _, _, kind @ ..] => kind.starts_with(b"WAVE"),
            [_, _, _, _, b'f', b't', b'y', b'p', kind @ ..] => {
                kind.starts_with(b"M4A ") || extension(name) == "m4a"
            }
            _ if extension(name) == "mp3" => !first.is_empty(),
            _ => [&b"ID3"[..], b"fLaC", b"OggS"]
                .iter()
                .any(|begins| first.starts_with(begins)),
        }
    }
}
