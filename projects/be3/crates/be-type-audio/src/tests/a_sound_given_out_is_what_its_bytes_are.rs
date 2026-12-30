use super::*;
use be_sdk_type_guest::FileForm;

#[test]
fn a_sound_given_out_is_what_its_bytes_are() {
    let given = |name: &str, bytes: &[u8]| {
        let sound = AudioFile::from_file(name, bytes.to_vec());
        let file = sound.to_file().expect("a sound is a file");
        (file.extension, file.media_type)
    };
    let is = |extension: &str, media_type: &str| (extension.to_owned(), media_type.to_owned());
    let wave = b"RIFF\0\0\0\0WAVEfmt ";
    assert_eq!(given("song", wave), is("wav", "audio/wav"));
    assert_eq!(given("song.wav", wave), is("wav", "audio/wav"));
    assert_eq!(given("song", b"fLaC\0"), is("flac", "audio/flac"));
    assert_eq!(given("song", &ogg(b"\x01vorbis")), is("ogg", "audio/ogg"));
    assert_eq!(given("song", b"ID3\x04"), is("mp3", "audio/mpeg"));
    assert_eq!(given("song.mp3", b"\xff\xfb\0"), is("mp3", "audio/mpeg"));
    assert_eq!(given("memo", b"\0\0\0\x20ftypM4A "), is("m4a", "audio/mp4"));
}
