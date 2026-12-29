use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::{EditorCommand, TextBuffer, TextLanguage};
use std::sync::Arc;

#[test]
fn a_finger_beside_a_markdown_checkbox_toggles_it_up_to_its_text() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let document = build_node(move || {
        let document = Arc::new(TextBuffer::new(b"- [ ] buy milk"))
            as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        held.update(|held| *held = Some(state));
        view! {
            <TextArea state={state} />
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.main_pointer(crate::MainPointer::Coarse);
    harness.settle();
    let state = held.get_untracked().expect("the text area was built");
    let checkbox = harness.rect(harness.find("text.checkbox.0"));
    let letter = text_caret(&mut harness, state, "- [ ] ".len());
    let y = checkbox.center().y;
    assert!(letter.min.x > checkbox.max.x + 4.0);
    let mut toggled_at = |x: f32| {
        let before = state.bytes();
        let at = pos2(x, y);
        harness.touch(TouchPhase::Start, at);
        let output = harness.touch(TouchPhase::End, at);
        harness.advance(Duration::from_secs(1));
        harness.frame(Vec::new());
        let typing = output.main().window.requests.ime.is_some();
        (state.bytes() != before, typing)
    };
    assert_eq!(toggled_at(checkbox.center().x), (true, false));
    assert_eq!(
        toggled_at(letter.min.x - 1.0),
        (true, false),
        "just short of the text is the box's, which opens no keyboard"
    );
    assert_eq!(
        toggled_at(letter.min.x + 3.0),
        (false, true),
        "the first letter is the text's"
    );
}
