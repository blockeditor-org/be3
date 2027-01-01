use super::*;
use crate::primitives::Text;
use crate::reactive::{NodeRef, component, create_signal};
use crate::styled::List;
use crate::styled::*;

#[component]
fn Phrases(secret: bool, text: NodeRef, field: NodeRef) -> NodeId {
    if secret {
        provide_secret_text();
    }
    view! {
        <List spacing=Space::Sm>
            <SelectableText>
                <Text @node_ref=&text>"abandon ability"</Text>
            </SelectableText>
            <TextInput @node_ref=&field value={create_signal("zoo".to_owned())} label="Key" />
        </List>
    }
}

#[test]
fn what_is_copied_of_a_secret_text_is_marked_so() {
    let _root = crate::reactive::RootScope::new();
    for secret in [false, true] {
        let (text, field) = (NodeRef::new(), NodeRef::new());
        let document = build_node(move || {
            view! {
                <Phrases secret text field />
            }
        });
        let mut harness = Harness::new(document);
        harness.frame(Vec::new());
        for (node, says) in [(text, "abandon ability"), (field, "zoo")] {
            harness.click(harness.center(node.get()));
            harness.frame(pressed_with(Key::A, Modifiers::CTRL));
            let frame = harness.frame(pressed_with(Key::C, Modifiers::CTRL));
            assert_eq!(frame.copied_text().as_deref(), Some(says));
            let copied = frame.copied.expect("it was copied");
            assert_eq!(copied.is_secret(), secret, "{says}");
        }
    }
}
