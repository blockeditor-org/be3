use super::*;

#[test]
fn a_track_must_hold_sound_and_round_trips() {
    assert!(
        !AudioFile::claims("silence.wav", &[]),
        "an empty file holds no sound"
    );
    let wave = b"RIFF\0\0\0\0WAVEfmt ";
    assert!(AudioFile::claims("take", wave) && AudioFile::claims("take.bin", &ogg(b"\x01vorbis")));
    assert!(AudioFile::claims("old.mp3", &[0, 0, 0xff, 0xfb]));
    assert!(AudioFile::claims("take", &ogg(b"\x7fFLAC\x01")));
    assert!(
        !AudioFile::claims("talk.ogg", &ogg(b"OpusHead")),
        "nothing here plays it"
    );
    assert!(!AudioFile::claims(
        "notes",
        b"ID3 tags are at the start of a file"
    ));
    assert!(!AudioFile::claims(
        "take.wav",
        b"A text that is called a sound"
    ));
    assert!(!AudioFile::claims("film.mp4", b"\0\0\0\x20ftypisom"));

    let track = AudioFile::from_file("song.flac", vec![1, 2, 3]);
    let read = AudioContent::decode(&track.encode()).unwrap();
    assert_eq!(read, track);
    assert_eq!(BlockContent::name(&read).as_deref(), Some("song.flac"));
}
