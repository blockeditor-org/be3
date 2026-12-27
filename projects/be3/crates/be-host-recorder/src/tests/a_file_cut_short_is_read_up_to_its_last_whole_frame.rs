use super::*;

#[test]
fn a_file_cut_short_is_read_up_to_its_last_whole_frame() {
    let directory = Directory::new("a_file_cut_short_is_read_up_to_its_last_whole_frame");
    let path = directory.0.join("1-0-0");
    for bytes in [&b"first "[..], b"second ", b"third"] {
        crate::logs::append(&path, bytes).expect("it is appended");
    }
    let mut written = std::fs::read(&path).expect("it is there");
    let named = |name: &str, bytes: &[u8]| (name.to_owned(), bytes.to_vec());
    let unpacked = |recording: &[u8], cut: Option<&str>| Unpacked {
        recording: recording.to_vec(),
        cut: cut.map(str::to_owned),
    };
    let large = named("1-large-0a", b"no zstd");
    assert_eq!(
        logs::unpack([large, named("1-0-0", &written)]),
        unpacked(b"first second third", None),
        "a large frame lost is one frame lost"
    );
    written.pop();
    assert_eq!(
        logs::unpack([named("1-0-0", &written), named("1-0-1", b"no zstd")]),
        unpacked(b"first second ", Some("1-0-0"))
    );
}
