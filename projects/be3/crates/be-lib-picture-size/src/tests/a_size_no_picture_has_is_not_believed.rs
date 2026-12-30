use super::*;

fn bitmap(width: i32, height: i32) -> Vec<u8> {
    let header = [&b"BM"[..], &[0; 16]].concat();
    [&header[..], &width.to_le_bytes(), &height.to_le_bytes()].concat()
}

#[test]
fn a_size_no_picture_has_is_not_believed() {
    assert_eq!(picture_size("photo", &bitmap(300, 200)), Some((300, 200)));
    assert_eq!(picture_size("photo", &bitmap(65_535, 1)), Some((65_535, 1)));
    for (width, height) in [(65_536, 1), (0, 200), (300, 0), (300, -200)] {
        assert_eq!(
            picture_size("photo", &bitmap(width, height)),
            None,
            "{width} by {height}"
        );
    }
    let text = b"BMW, Audi and Mercedes are all car makers";
    assert_eq!(
        picture_size("photo", text),
        None,
        "a text reads letters as its size"
    );
    assert_eq!(picture_size("photo", b"no picture"), None);
    assert_eq!(picture_size("photo", b""), None);
    let tiff = [
        &b"II*\0\x08\0\0\0\x02\0"[..],
        b"\0\x01\x04\0\x01\0\0\0\x2c\x01\0\0",
        b"\x01\x01\x04\0\x01\0\0\0\xc8\0\0\0",
        &[0; 4],
    ]
    .concat();
    assert_eq!(picture_size("Scan.TIF", &tiff), Some((300, 200)));
    assert_eq!(picture_size("Red.nef", &tiff), None, "a camera's raw");
    assert_eq!(picture_size("tasks.txt", b"P1 3 4 tickets"), None);
}
