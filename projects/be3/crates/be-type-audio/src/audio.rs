use be_wasm_schema::{Schema, Unknown};
use uuid::Uuid;

use be_block_content::blob::{Blob, BlobKind};
use be_block_content::plain::{extension, media_type_of};
use be_sdk_type_guest::BlobFile;

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct AudioHeader {
    pub source_name: String,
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

    fn header(name: &str) -> AudioHeader {
        AudioHeader {
            source_name: name.to_owned(),
            ..AudioHeader::default()
        }
    }

    fn media_type(header: &AudioHeader, first: &[u8]) -> String {
        let name = &header.source_name;
        sound_of(name, first)
            .unwrap_or_else(|| media_type_of(name))
            .to_owned()
    }

    fn claims(name: &str, first: &[u8]) -> bool {
        sound_of(name, first).is_some()
    }
}

/// The media type of a sound by how its file begins, whatever it is called; none for a file that is
/// no sound. An MP3 may begin with anything before its first frame, and an MP4 with sound alone like
/// one with a picture, so those go by the name too.
fn sound_of(name: &str, first: &[u8]) -> Option<&'static str> {
    let named = |of: &str| extension(name) == of;
    match first {
        [] => None,
        [b'R', b'I', b'F', b'F', _, _, _, _, kind @ ..] => {
            kind.starts_with(b"WAVE").then_some("audio/wav")
        }
        [_, _, _, _, b'f', b't', b'y', b'p', kind @ ..] => {
            (kind.starts_with(b"M4A ") || named("m4a")).then_some("audio/mp4")
        }
        [b'f', b'L', b'a', b'C', ..] => Some("audio/flac"),
        [b'O', b'g', b'g', b'S', ..] => ogg_plays(first).then_some("audio/ogg"),
        [b'I', b'D', b'3', 2..=4, ..] => Some("audio/mpeg"),
        _ => named("mp3").then_some("audio/mpeg"),
    }
}

/// Whether an Ogg file holds what be-lib-audio-play decodes, by its first page: an Opus or a video
/// is one too.
fn ogg_plays(first: &[u8]) -> bool {
    // A page's header ends with how many lengths follow it, one byte each, and then its first packet.
    let packet = first
        .get(26)
        .and_then(|&count| first.get(27 + usize::from(count)..));
    packet
        .is_some_and(|packet| packet.starts_with(b"\x01vorbis") || packet.starts_with(b"\x7fFLAC"))
}
