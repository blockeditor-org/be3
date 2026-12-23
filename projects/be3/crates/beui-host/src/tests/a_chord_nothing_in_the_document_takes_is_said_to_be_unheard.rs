use super::*;
use crate::KeyChord;
use crate::reactive::*;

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
    let mut unheard = |inputs: Vec<Input>| {
        let output = harness.frame(inputs);
        output.main().window.requests.unheard_keys.clone()
    };
    let tab = vec![key_event(Key::Tab, true)];
    assert_eq!(unheard(tab), [], "Tab moved the focus to the button");
    let chord = KeyChord::new(Key::P, Modifiers::NONE);
    assert_eq!(unheard(vec![key_event(Key::P, true)]), [chord]);
    assert_eq!(unheard(Vec::new()), [], "said once, the frame it happened");
}
