use super::*;
use crate::reactive::*;
use beui_core::types::KeyChord;

#[test]
fn a_chord_nothing_in_the_document_takes_is_said_to_be_unheard() {
    let _root = crate::reactive::RootScope::new();
    let button = NodeRef::new();
    let document = build_node({
        let button = button.clone();
        move || {
            view! {
                <LabelledButton @node_ref={&button} label="Button" />
            }
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let unheard = |harness: &Harness| {
        let output = harness.output().expect("a frame ran");
        output.main().window.requests.unheard_keys.clone()
    };
    harness.key(Key::Tab, Modifiers::NONE);
    assert_eq!(unheard(&harness), [], "Tab moved the focus to the button");
    harness.key(Key::P, Modifiers::CTRL);
    assert_eq!(unheard(&harness), [KeyChord::new(Key::P, Modifiers::CTRL)]);
    harness.frame(Vec::new());
    assert_eq!(unheard(&harness), [], "said once, the frame it happened");
}
