use super::*;
use crate::reactive::*;
use crate::unstyled::{CaretKind, RemoteTextCursor, TextAreaState, TextRowHandle};
use beui_text_editor_core::{EditorCommand, TextBuffer, TextLanguage};
use std::sync::Arc;

const TEXT: &str = "first\nsecond\nthird line\n- [ ] buy milk\nlast";

type Rows = Rc<RefCell<Vec<TextRowHandle>>>;

/// What marks each line that has a cursor, by the row that shows it.
fn shown(rows: &Rows) -> Vec<(usize, String)> {
    let rows = rows.borrow();
    let marked = rows.iter().map(|row| {
        let selected = row.selections.get_untracked().into_iter();
        let selected = selected.map(|selected| {
            let who = match selected.remote {
                Some(color) => format!("{color:?}"),
                None => "I".to_owned(),
            };
            format!("{who} {}..{}", selected.range.start, selected.range.end)
        });
        let carets = row.carets.get_untracked().into_iter();
        let carets = carets.filter(|caret| matches!(caret.kind, CaretKind::Remote(_)));
        let carets = carets.map(|caret| format!("they {}", caret.at));
        selected.chain(carets).collect::<Vec<_>>().join(", ")
    });
    let marked = marked.enumerate();
    marked.filter(|(_, marked)| !marked.is_empty()).collect()
}

#[test]
fn cursors_below_an_edit_stand_where_they_did_on_their_lines() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let text =
        Arc::new(TextBuffer::new(TEXT.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
    let edited = text.clone();
    let remote = create_signal(Vec::new());
    let rows = Rows::default();
    let seen = rows.clone();
    let document = build_node(move || {
        let state = TextAreaState::new(text);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        held.update(|held| *held = Some(state));
        view! {
            <unstyled::TextArea
                state
                line_numbers=false
                remote_cursors={remote}
                geometry={styled::text_area_geometry(
                    styled::TextSize::Body,
                    styled::Padding::symmetric(styled::Space::Lg, styled::Space::Md),
                )}
                document={styled::use_document_geometry()}
                text={move |row: TextRowHandle| {
                    seen.borrow_mut().push(row);
                    view! {
                        <styled::DocumentText row />
                    }
                }}
            />
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let at = |state: TextAreaState, word: &str| {
        let text = String::from_utf8(state.bytes().to_vec()).expect("the text is text");
        text.find(word).expect("the word is in the text")
    };
    let color: beui_view::types::Color = Color32::from_rgb(200, 40, 40).into();
    let place = |harness: &mut Harness| {
        crate::native::with_reactive_scope(harness.document_mut(), || {
            let third = at(state, "third");
            remote.set(vec![RemoteTextCursor {
                selection: third + 1..third + 4,
                caret: third + 4,
                color,
            }]);
            state.select(at(state, "second") + 3..third + 5);
        });
        harness.frame(Vec::new());
    };
    place(&mut harness);
    let before = shown(&rows);
    assert_eq!(before.len(), 2, "two lines have cursors: {before:?}");

    crate::native::with_reactive_scope(harness.document_mut(), || {
        state.select(2..2);
        state.execute(EditorCommand::InsertText(b"xyz"));
    });
    harness.frame(Vec::new());
    place(&mut harness);
    assert_eq!(shown(&rows), before, "each stands where it did on its line");

    // A newline in place of a letter above: each cursor is at the byte it was, a line further down.
    crate::native::with_reactive_scope(harness.document_mut(), || {
        edited.edit(Vec::new(), &mut |edit| edit.replace(2, 1, b"\n"));
        state.sync();
    });
    harness.frame(Vec::new());
    let below = |(row, marked): &(usize, String)| (row + 1, marked.clone());
    assert_eq!(shown(&rows), before.iter().map(below).collect::<Vec<_>>());

    // Another colour, and nothing else.
    let other: beui_view::types::Color = Color32::from_rgb(40, 40, 200).into();
    crate::native::with_reactive_scope(harness.document_mut(), || {
        remote.update(|remote| remote[0].color = other);
    });
    harness.frame(Vec::new());
    let (is, was) = (format!("{other:?}"), format!("{color:?}"));
    let recolored = |(row, marked): &(usize, String)| (row + 1, marked.replace(&was, &is));
    assert_eq!(
        shown(&rows),
        before.iter().map(recolored).collect::<Vec<_>>()
    );

    let line = at(state, "third") + 7;
    let caret = text_caret(&mut harness, state, line);
    harness.click(pos2(caret.min.x + 0.25, caret.center().y));
    assert_eq!(state.caret_indices(), [line], "a click lands on its byte");

    let checkbox = harness.center(harness.find("text.checkbox.4"));
    harness.click(checkbox);
    harness.frame(Vec::new());
    assert_eq!(
        String::from_utf8(state.bytes().to_vec()).expect("the text is text"),
        "fi\nyzrst\nsecond\nthird line\n- [x] buy milk\nlast"
    );
}
