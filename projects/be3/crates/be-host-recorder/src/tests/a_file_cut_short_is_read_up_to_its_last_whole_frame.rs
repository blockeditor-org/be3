use super::*;

#[test]
fn a_file_cut_short_is_read_up_to_its_last_whole_frame() {
    let directory = Directory::new("a_file_cut_short_is_read_up_to_its_last_whole_frame");
    let path = directory.0.join("1-0-0");
    for bytes in [&b"first "[..], b"second ", b"third"] {
        crate::logs::append(&path, bytes).expect("it is appended");
    }
    let mut written = std::fs::read(&path).expect("it is there");
    assert_eq!(crate::unpack([written.clone()]), b"first second third");
    written.pop();
    assert_eq!(
        crate::unpack([written, b"no zstd".to_vec()]),
        b"first second "
    );
}
