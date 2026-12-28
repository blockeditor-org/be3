use super::*;

fn cursor(selection: Range<usize>, caret: usize) -> RemoteTextCursor {
    RemoteTextCursor {
        selection,
        caret,
        color: Color::BLACK,
    }
}

#[test]
fn others_are_told_by_their_selections_and_the_lines_of_their_carets() {
    let text = "a brave\nnew\nworld";
    let lines = Lines::new(text.as_bytes(), TextLanguage::PlainText);

    assert_eq!(others(text.as_bytes(), &lines, &[], false), None);
    assert_eq!(
        others(text.as_bytes(), &lines, &[cursor(2..7, 7)], false).as_deref(),
        Some("Another person selects \u{201c}brave\u{201d}"),
    );
    assert_eq!(
        others(text.as_bytes(), &lines, &[cursor(9..9, 9)], false).as_deref(),
        Some("Another person's caret is on line 2"),
    );
    assert_eq!(
        others(
            text.as_bytes(),
            &lines,
            &[
                cursor(0..0, 0),
                cursor(8..11, 11),
                cursor(12..12, 12),
                cursor(40..40, 40)
            ],
            false,
        )
        .as_deref(),
        Some(
            "Another person's caret is on line 1; another person selects \u{201c}new\u{201d}; \
             another person's caret is on line 3; another person's caret is on line 3"
        ),
    );
}
