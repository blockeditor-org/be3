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
    let starts = rows::line_starts(text.as_bytes());

    assert_eq!(others(text.as_bytes(), &starts, &[], false), None);
    assert_eq!(
        others(text.as_bytes(), &starts, &[cursor(2..7, 7)], false).as_deref(),
        Some("Another person selects \u{201c}brave\u{201d}"),
    );
    assert_eq!(
        others(text.as_bytes(), &starts, &[cursor(9..9, 9)], false).as_deref(),
        Some("Another person's caret is on line 2"),
    );
    assert_eq!(
        others(
            text.as_bytes(),
            &starts,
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
    // A text of one line may have no starts at all.
    assert_eq!(
        others(b"brave", &[], &[cursor(3..3, 3)], false).as_deref(),
        Some("Another person's caret is on line 1"),
    );
}
