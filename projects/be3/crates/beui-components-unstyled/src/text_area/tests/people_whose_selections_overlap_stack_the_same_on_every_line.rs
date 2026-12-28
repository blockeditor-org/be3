use super::*;
use crate::text_area::cursors::{TextCursors, Told};

/// Whoever is over another on one line is on all of them, also where one selects to the line's end
/// and the other only to a place on it.
#[test]
fn people_whose_selections_overlap_stack_the_same_on_every_line() {
    let text = "first\nsecond\nthird\nfourth\n";
    let person = |selection: Range<usize>, red: u8| RemoteTextCursor {
        caret: selection.end,
        selection,
        color: beui_view::types::Color32::from_rgb(red, 0, 0).into(),
    };
    let remote = vec![person(0..text.len(), 1), person(8..21, 2)];
    let colors: Vec<_> = remote.iter().map(|person| Some(person.color)).collect();
    let told = Told {
        carets: Vec::new(),
        selections: vec![8..16],
        handles: Vec::new(),
        remote,
        dropped: None,
    };
    let lines = Lines::new(text.as_bytes(), TextLanguage::PlainText);
    let cursors = TextCursors::new(told, &lines);
    let on = |line: usize| {
        let shown = cursors.on(line).selections.into_iter();
        shown.map(|selected| selected.by.color).collect::<Vec<_>>()
    };

    assert_eq!(on(0), [colors[0]]);
    assert_eq!(on(1), [None, colors[0], colors[1]]);
    assert_eq!(on(2), [None, colors[0], colors[1]]);
    assert_eq!(on(3), [colors[0], colors[1]]);
}
