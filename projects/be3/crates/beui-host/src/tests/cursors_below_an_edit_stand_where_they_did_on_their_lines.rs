use super::*;
use crate::reactive::*;
use crate::unstyled::{CaretKind, RemoteTextCursor, TextAreaState, TextRowHandle};
use beui_text_editor_core::{EditorCommand, TextBuffer, TextLanguage};
use std::sync::Arc;

const TEXT: &str = "first\nsecond\nthird line\n- [ ] buy milk\nlast";

type Rows = Rc<RefCell<Vec<TextRowHandle>>>;

fn shown(rows: &Rows) -> Vec<String> {
    let rows = rows.borrow();
    let marked = rows.iter().map(|row| {
        let selected = row.selections.get_untracked().into_iter();
        let selected = selected.map(|selected| {
            let who = if selected.remote.is_some() {
                "they"
            } else {
                "I"
            };
            format!("{who} {}..{}", selected.range.start, selected.range.end)
        });
        let carets = row.carets.get_untracked().into_iter();
        let carets = carets.filter(|caret| matches!(caret.kind, CaretKind::Remote(_)));
        let carets = carets.map(|caret| format!("they {}", caret.at));
        selected.chain(carets).collect::<Vec<_>>().join(", ")
    });
    marked.filter(|marked| !marked.is_empty()).collect()
}

#[test]
fn cursors_below_an_edit_stand_where_they_did_on_their_lines() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let remote = create_signal(Vec::new());
    let rows = Rows::default();
    let seen = rows.clone();
    let document = build_node(move || {
        let document =
            Arc::new(TextBuffer::new(TEXT.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        held.update(|held| *held = Some(state));
        view! {
            <unstyled::TextArea
                state
                line_numbers=false
                remote_cursors={remote}
                geometry={styled::text_area_geometry(
                    styled::TextSize::Base,
                    styled::Padding::symmetric(styled::Space::Lg, styled::Space::Md),
                )}
                document={styled::document_geometry()}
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

    let line = at(state, "third") + 7;
    let caret = text_caret(&mut harness, state, line);
    harness.click(pos2(caret.min.x + 0.25, caret.center().y));
    assert_eq!(state.caret_indices(), [line], "a click lands on its byte");

    let marker = at(state, "[ ]");
    let checkbox = text_caret(&mut harness, state, marker);
    harness.click(pos2(checkbox.min.x + 9.0, checkbox.center().y));
    harness.frame(Vec::new());
    assert_eq!(
        String::from_utf8(state.bytes().to_vec()).expect("the text is text"),
        "fixyzrst\nsecond\nthird line\n- [x] buy milk\nlast"
    );
}
