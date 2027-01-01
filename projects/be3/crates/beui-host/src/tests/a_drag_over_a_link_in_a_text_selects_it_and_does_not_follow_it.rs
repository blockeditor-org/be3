use super::*;

#[test]
fn a_drag_over_a_link_in_a_text_selects_it_and_does_not_follow_it() {
    let _root = crate::reactive::RootScope::new();
    let (mut harness, text, followed) = text_with_link(600.0, true);
    let (from, to) = (
        spot_in(&harness, &text, LINK_AT + 2, 0.0),
        spot_in(&harness, &text, LINK_AT + 6, 0.0),
    );
    harness.drag(from, to);
    let copied = harness.frame(pressed_with(Key::C, Modifiers::CTRL));
    assert_eq!(copied.copied_text().as_deref(), Some("link"));
    assert_eq!(followed.get_untracked(), 0, "a drag within it is no press");

    harness.click(from);
    assert_eq!(followed.get_untracked(), 1, "a click still is");
}
