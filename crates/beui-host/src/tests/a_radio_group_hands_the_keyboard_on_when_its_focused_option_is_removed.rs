use super::*;
use crate::native::with_reactive_scope;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{ChoiceKind, ChoiceOption, ChoiceOptionHandle};

/// A radio group (any `Choice` but a dock's tab bar) whose focused option is taken away hands
/// the keyboard to the option now in its place.
#[test]
fn a_radio_group_hands_the_keyboard_on_when_its_focused_option_is_removed() {
    let _root = crate::reactive::RootScope::new();
    let values = create_signal(vec![0usize, 1, 2]);
    let selected = create_signal(Some(1usize));
    let document = build_node(move || {
        view! {
            <unstyled::Choice
                options={view! {
                    <ForEach value={values}>|value: usize| {
                        view! {
                            <ChoiceOption
                                @test_id={format!("radio.{value}")}
                                value
                                label={format!("Option {value}")}
                            />
                        }
                    }</ForEach>
                }}
                selected={selected}
                kind=ChoiceKind::Radio
                spacing=4.0
            >|_: ChoiceOptionHandle<usize>| {
                view! {
                    <Frame width=80.0 height=24.0 />
                }
            }</unstyled::Choice>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    let holds = |harness: &Harness, id: &str| {
        let node = harness.document().find_test_id(id);
        node.is_some() && harness.document().focused_node() == node
    };
    assert!(holds(&harness, "radio.1"), "Tab enters at the selected option");

    with_reactive_scope(harness.document_mut(), || values.set(vec![0, 2]));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(
        holds(&harness, "radio.2"),
        "the option now in the removed one's place holds the keyboard"
    );
}
