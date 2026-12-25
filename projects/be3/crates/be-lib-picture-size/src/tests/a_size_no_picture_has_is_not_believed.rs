use super::*;

fn bitmap(width: i32, height: i32) -> Vec<u8> {
    let header = [&b"BM"[..], &[0; 16]].concat();
    [&header[..], &width.to_le_bytes(), &height.to_le_bytes()].concat()
}

#[test]
fn a_size_no_picture_has_is_not_believed() {
    assert_eq!(picture_size(&bitmap(300, 200)), Some((300, 200)));
    assert_eq!(picture_size(&bitmap(65_535, 1)), Some((65_535, 1)));
    for (width, height) in [(65_536, 1), (0, 200), (300, 0), (300, -200)] {
        assert_eq!(
            picture_size(&bitmap(width, height)),
            None,
            "{width} by {height}"
        );
    }
    let text = b"BMW, Audi and Mercedes are all car makers";
    assert_eq!(picture_size(text), None, "a text reads letters as its size");
    assert_eq!(picture_size(b"no picture"), None);
    assert_eq!(picture_size(b""), None);
}
