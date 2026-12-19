use super::*;

#[test]
fn a_press_handed_to_a_child_with_a_world_waits_for_its_new_view() {
    let frame = child(pos2(0.0, 0.0), (800, 600));
    let before = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
    let mut handoff = Handoff::default();
    handoff.heard(&button(pos2(150.0, 120.0), true), Modifiers::NONE);
    handoff.hand(
        Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0)),
        CHILD,
        (800.0, 600.0),
        Some(Some(before)),
    );
    assert!(
        handoff
            .replay(|_| Some(&frame), |_| Some(before))
            .is_empty(),
        "drawn at its new size, but with the view it had"
    );
    let after = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0));
    assert_eq!(handoff.replay(|_| Some(&frame), |_| Some(after)).len(), 2);
}
