use be_sdk_beui::Editor;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::icons::ICON_FILE_HEADPHONE;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_audio::AudioContent;
use uuid::Uuid;

use crate::root::AudioRoot;
use be_type_audio::{AudioFile, BlobFile};

mod a_new_one_is_made_of_the_files_its_type_reads;
mod a_playing_track_shows_its_position;
mod a_track_on_a_phone_on_its_side_shows_its_panel_beside_it;
mod a_track_on_a_phone_shows_its_panel_below_it;
mod a_track_played_to_its_end_shows_it_ended;
mod a_track_the_output_refuses_says_why;
mod play_decodes_the_track_and_plays_it_on_the_sound_output;
mod the_replace_panel_stands_beside_the_player;

/// A mono 16-bit WAV at `rate` frames a second, `frames` long, whose frame `n` is `n % 100`.
fn wav(rate: u32, frames: u32) -> Vec<u8> {
    let data = frames * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    for frame in 0..frames {
        wav.extend(((frame % 100) as i16).to_le_bytes());
    }
    wav
}

/// What `wav(_, frames)` decodes to.
fn decoded(frames: u32) -> Vec<f32> {
    (0..frames)
        .map(|frame| (frame % 100) as f32 / 32768.0)
        .collect()
}

/// An editor of a track a second long at 1 kHz.
fn editor() -> (BeuiTest<AudioRoot>, Editor) {
    editor_of(AudioFile::from_file("song.wav", wav(1000, 1000)))
}

fn editor_of(track: AudioContent) -> (BeuiTest<AudioRoot>, Editor) {
    let block = Uuid::new_v4();
    let host = Host::default();
    host.set_editable(true);
    let owner = open(&host, block);
    let editor = *owner;
    let mut test = BeuiTest::new(owner);
    test.hold(None, track);
    test.of_kind(
        AudioContent::CONTENT_TYPE,
        ICON_FILE_HEADPHONE,
        [65, 145, 210],
    );
    test.run();
    (test, editor)
}
