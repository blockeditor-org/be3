use super::*;

#[test]
fn a_drag_from_beside_a_link_that_wraps_selects_the_text_there() {
    let _root = crate::reactive::RootScope::new();
    let (mut harness, text, _followed) = text_with_link(200.0, true);
    let second = spot_in(&harness, &text, LINK_AT + 1, 0.0).y;
    let (from, to) = (
        spot_in(&harness, &text, 18, 0.0),
        spot_in(&harness, &text, 22, 0.0),
    );
    assert_eq!(
        from.y, second,
        "what is dragged over is on the link's first line"
    );
    harness.drag(from, to);
    let copied = harness.frame(pressed_with(Key::C, Modifiers::CTRL));
    assert_eq!(copied.copied_text().as_deref(), Some("then"));
}
