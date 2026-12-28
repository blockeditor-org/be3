use super::*;

#[test]
fn lines_fold_as_they_did_until_one_stands_deeper_or_is_added() {
    let text = b"outer\n    inner\n\nlast".to_vec();
    let lines = Lines::new(&text, TextLanguage::PlainText);
    let edited = |at: usize, delete: usize, insert: &[u8]| {
        let mut text = text.clone();
        text.splice(at..at + delete, insert.iter().copied());
        let changes = TextChanges::replace(at, delete, insert.len());
        lines.after(&text, &changes).folding()
    };
    assert_eq!(edited(3, 1, b"x "), lines.folding());
    assert_ne!(edited(6, 0, b" "), lines.folding());
    assert_ne!(edited(4, 0, b"\n"), lines.folding());
    assert_ne!(edited(16, 0, b"x"), lines.folding());
}
