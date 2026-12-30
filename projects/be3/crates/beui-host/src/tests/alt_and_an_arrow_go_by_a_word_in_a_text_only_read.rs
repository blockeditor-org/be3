use super::*;
use crate::reactive::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

/// An action that takes them ahead of the focus, as a dock's Back does, leaves them to any text with
/// a caret.
#[test]
fn alt_and_an_arrow_go_by_a_word_in_a_text_only_read() {
    const ALT: Modifiers = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let _root = crate::reactive::RootScope::new();
    let heard = create_signal(0);
    let (text, control) = (NodeRef::new(), NodeRef::new());
    let state = TextAreaState::new(Arc::new(TextBuffer::new(b"two words")));
    let document = build_node(move || {
        Action::new("test.back", "Back", move || {
            heard.update(|heard| *heard += 1)
        })
        .shortcut(Chord::key(Key::ArrowLeft).alt())
        .at(beui::KeyAt::Window)
        .capture()
        .register();
        view! {
            <List spacing=0.0>
                <Frame @node_ref=&text height=100.0>
                    <TextArea state={state} read_only=true />
                </Frame>
                <unstyled::Button @node_ref=&control>
                    <ButtonFace label="Control" />
                </unstyled::Button>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.click(harness.center(text.get()));
    harness.key(Key::End, Modifiers::NONE);
    harness.key(Key::ArrowLeft, ALT);
    assert_eq!(heard.get_untracked(), 0);
    assert_eq!(state.caret_indices(), ["two ".len()]);

    harness.click(harness.center(control.get()));
    harness.key(Key::ArrowLeft, ALT);
    assert_eq!(heard.get_untracked(), 1);
}
