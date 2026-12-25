use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_pin_a_narrowed_toolbar_has_no_room_for_leaves_the_focus_to_more() {
    let _root = crate::reactive::RootScope::new();
    let room = create_signal(ToolbarRoom::Wide);
    let document = build_node(move || {
        let undo = Action::new("undo", "Undo", || {})
            .glyph(crate::icons::ICON_UNDO_2)
            .pin(Pin::Icon)
            .detached();
        let share = Action::new("share", "Share", || {})
            .pin(Pin::Label)
            .detached();
        let menu = vec![MenuNode::action(&undo), MenuNode::action(&share)];
        view! {
            <Toolbar actions=menu room />
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let holds = |harness: &Harness, test_id: &str| {
        let document = harness.document();
        document
            .find_test_id(test_id)
            .is_some_and(|node| document.focus_is_within(node))
    };

    harness.key(Key::Tab, Modifiers::NONE);
    assert!(holds(&harness, "actions.pin.undo"));
    room.set(ToolbarRoom::Narrow);
    harness.settle();
    assert!(
        holds(&harness, "actions.pin.undo"),
        "a pin that stays keeps the focus"
    );
    room.set(ToolbarRoom::Wide);
    harness.settle();
    harness.key(Key::ArrowRight, Modifiers::NONE);
    assert!(holds(&harness, "actions.pin.share"));
    room.set(ToolbarRoom::Narrow);
    harness.settle();
    assert!(
        holds(&harness, "actions.menu"),
        "the menu that takes a pin takes its focus"
    );
}
