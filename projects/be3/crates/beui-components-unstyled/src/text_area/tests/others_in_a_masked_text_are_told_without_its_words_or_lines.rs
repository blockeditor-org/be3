use super::*;

#[test]
fn others_in_a_masked_text_are_told_without_its_words_or_lines() {
    let text = b"hunter2\nsecret";
    let lines = Lines::new(text, TextLanguage::PlainText);
    let selecting = RemoteTextCursor {
        selection: 0..6,
        caret: 6,
        color: Color::BLACK,
    };
    let typing = RemoteTextCursor {
        selection: 10..10,
        caret: 10,
        color: Color::BLACK,
    };

    assert_eq!(
        others(text, &lines, &[selecting, typing], true).as_deref(),
        Some("Another person selects some of it; another person is in it"),
    );
}
