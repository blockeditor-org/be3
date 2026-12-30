use be_block_content::BlockContent;

use crate::{AudioContent, AudioFile, BlobFile};

/// An Ogg file whose first packet is `packet`.
fn ogg(packet: &[u8]) -> Vec<u8> {
    [&b"OggS"[..], &[0; 22], &[1, packet.len() as u8], packet].concat()
}

mod a_picked_m4a_file_is_imported_as_audio;
mod a_sound_given_out_is_what_its_bytes_are;
mod a_track_must_hold_sound_and_round_trips;
mod every_extension_it_lists_has_a_media_type;
