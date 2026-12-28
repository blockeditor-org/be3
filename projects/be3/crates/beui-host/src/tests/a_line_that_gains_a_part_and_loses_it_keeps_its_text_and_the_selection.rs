use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::{Document as _, EditorCommand, TextBuffer, TextLanguage};
use std::sync::Arc;

const SELECTED: &str = "words";

/// The nodes that show what is selected of `text` as someone else puts `put` in place of `taken`,
/// which is there once, and takes it back. The harness checks that what shows of it is damaged.
fn gains_and_loses(text: &str, taken: &str, put: &str) {
    let _root = crate::reactive::RootScope::new();
    let buffer = Arc::new(TextBuffer::new(text.as_bytes()));
    let edited = Arc::clone(&buffer);
    let held = create_signal::<Option<TextAreaState>>(None);
    let document = build_node(move || {
        let state = TextAreaState::new(buffer as Arc<dyn beui_text_editor_core::Document>);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        held.update(|held| *held = Some(state));
        view! {
            <Frame width=400.0 height=300.0>
                <Area state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.click(pos2(200.0, 20.0));
    let state = held.get_untracked().expect("the text area was built");
    let start = text
        .find(SELECTED)
        .expect("the text holds what is selected");
    crate::native::with_reactive_scope(harness.document_mut(), || {
        let at = |byte| state.with_core(|core| core.position(byte));
        state.execute(EditorCommand::SetSelection {
            anchor: at(start),
            focus: at(start + SELECTED.len()),
        });
    });
    harness.settle();
    let shown = |harness: &mut Harness| {
        let document = harness.document();
        let texts = document.texts_within(document.root().expect("the document has a root"));
        let node = texts
            .into_iter()
            .find(|node| document.text(*node).contains(SELECTED))
            .expect("what is selected shows");
        let ranges =
            crate::native::with_reactive_scope(harness.document_mut(), || state.selection_ranges());
        let [range] = &ranges[..] else {
            panic!("{ranges:?} is not one selection");
        };
        let caret = text_caret(harness, state, range.end);
        (node, range.clone(), caret)
    };
    let before = shown(&mut harness);
    let rects = text_rects(&harness);
    assert_eq!(before.1, start..start + SELECTED.len());

    let at = text.find(taken).expect("the text holds what is taken");
    let replace = |harness: &mut Harness, taken: &str, put: &str| {
        crate::native::with_reactive_scope(harness.document_mut(), || {
            edited.edit(Vec::new(), &mut |edit| {
                edit.replace(at, taken.len(), put.as_bytes());
            });
            state.sync();
        });
        harness.settle();
    };
    replace(&mut harness, taken, put);
    let with = shown(&mut harness);
    let moved = match start >= at + taken.len() {
        true => start + put.len() - taken.len(),
        false => start,
    };
    assert_eq!(with.1, moved..moved + SELECTED.len(), "with {put:?}");
    assert_eq!(with.0, before.0, "{put:?} built the text anew");
    assert_ne!(text_rects(&harness), rects, "{put:?} shows");

    replace(&mut harness, put, taken);
    assert_eq!(shown(&mut harness), before, "without {put:?}");
    assert_eq!(text_rects(&harness), rects, "without {put:?}");
}

#[test]
fn a_line_that_gains_a_part_and_loses_it_keeps_its_text_and_the_selection() {
    gains_and_loses("above\n\nsome words\n\nbelow", "some", "> some");
    gains_and_loses("above\n\nsome words\n\nbelow", "above\n", "```rs\n");
    gains_and_loses("above\n\n--x\n\nsome words", "--x", "---");
    gains_and_loses("| a | b |\n| x | - |\n| c | words |\n", "| x", "| -");
}
