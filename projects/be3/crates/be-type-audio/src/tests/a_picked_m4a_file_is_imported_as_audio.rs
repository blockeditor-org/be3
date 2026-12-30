use super::*;
use be_sdk_type_guest::FileForm;

/// "Import a file…" offers a file to the types that claim it (`FileForm::claims`): an .m4a,
/// which a file picker for audio accepts too, makes an audio block.
#[test]
fn a_picked_m4a_file_is_imported_as_audio() {
    assert!(AudioFile::FILE_EXTENSIONS.contains(&"m4a"));
    assert!(<AudioContent as FileForm>::claims(
        "voice memo.m4a",
        b"\0\0\0\x20ftypmp42"
    ));
    let bytes = b"\0\0\0\x20ftypmp42";
    let imported = <AudioContent as FileForm>::from_file(None, "voice memo.m4a", bytes.to_vec(), 1)
        .expect("an audio file imports");
    let back = imported.to_file().expect("it is a file again");
    assert_eq!(back.media_type, "audio/mp4");
    assert_eq!(back.bytes, bytes);
}
