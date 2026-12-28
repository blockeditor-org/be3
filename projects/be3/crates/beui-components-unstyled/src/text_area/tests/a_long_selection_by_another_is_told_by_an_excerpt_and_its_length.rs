use super::*;

#[test]
fn a_long_selection_by_another_is_told_by_an_excerpt_and_its_length() {
    // Thirty characters, some of them more than a byte long, so the cut must fall between
    // characters rather than bytes.
    let text = "brave new w\u{f6}rld, \u{e9}t\u{e9} after \u{e9}t\u{e9}";
    assert_eq!(text.chars().count(), 30);
    let cursor = RemoteTextCursor {
        selection: 0..text.len(),
        caret: text.len(),
        color: Color::BLACK,
    };

    assert_eq!(
        others(text.as_bytes(), &Lines::default(), &[cursor], false).as_deref(),
        Some(
            "Another person selects \u{201c}brave new w\u{f6}rld, \u{e9}t\u{e9} aft\u{2026}\u{201d} \
             (30 characters)"
        ),
    );
}
