use super::*;
use crate::primitives::List;
use crate::reactive::*;
use beui_core::window::TabEnd;

#[test]
fn a_document_that_hands_tab_on_says_which_end_tab_went_past() {
    let _root = crate::reactive::RootScope::new();
    let buttons: Vec<NodeRef> = (0..3).map(|_| NodeRef::new()).collect();
    let document = build_node({
        let buttons = buttons.clone();
        move || {
            view! {
                <List spacing=4.0>
                    <ForEach value={indices(buttons.len())}>|index: usize|
                        <LabelledButton
                            @node_ref={&buttons[index]}
                            label={format!("Button {index}")}
                        />
                    </ForEach>
                </List>
            }
        }
    });
    let buttons: Vec<NodeId> = buttons.iter().map(NodeRef::get).collect();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.document().input().set_tab_hands_on(true);
    let past = |harness: &Harness| {
        harness
            .output()
            .and_then(|output| output.main().window.requests.tabbed_past)
    };

    for button in &buttons {
        harness.key(Key::Tab, Modifiers::NONE);
        assert_eq!(harness.document().input().focused(), Some(*button));
        assert_eq!(past(&harness), None);
    }
    harness.key(Key::Tab, Modifiers::NONE);
    assert_eq!(
        harness.document().input().focused(),
        None,
        "past its last stop, Tab leaves the document rather than wrap"
    );
    assert_eq!(past(&harness), Some(TabEnd::Last));
    harness.frame(Vec::new());
    assert_eq!(past(&harness), None, "said once, the frame it happened");

    // Tabbed into from its host, at either end.
    assert!(harness.document_mut().tab_into(TabEnd::Last));
    assert_eq!(harness.document().input().focused(), Some(buttons[2]));
    assert!(harness.document_mut().tab_into(TabEnd::First));
    assert_eq!(harness.document().input().focused(), Some(buttons[0]));
    harness.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(harness.document().input().focused(), None);
    assert_eq!(past(&harness), Some(TabEnd::First));

    // A document that does not hand Tab on wraps.
    harness.document().input().set_tab_hands_on(false);
    assert!(harness.document_mut().tab_into(TabEnd::Last));
    harness.key(Key::Tab, Modifiers::NONE);
    assert_eq!(harness.document().input().focused(), Some(buttons[0]));
    assert_eq!(past(&harness), None);
}
