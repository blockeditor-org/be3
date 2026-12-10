use super::*;

#[test]
fn a_child_promoted_in_place_hears_its_press_at_once() {
    // Kept at its place and size, a child that pans and zooms keeps the view it laid out with:
    // nothing is waited for, and what the router sends it next reaches it.
    let card = child(pos2(100.0, 100.0), (200, 100));
    let mut handoff = Handoff::default();
    handoff.heard(&button(pos2(150.0, 120.0), true), Modifiers::NONE);
    assert_eq!(
        handoff.hand(card.bounds(), CHILD, (200.0, 100.0), None),
        Some(Some(Pointer::Mouse))
    );
    assert_eq!(handoff.replay(|_| Some(&card), |_| None).len(), 2);
    let released = Delivery {
        target: CHILD,
        surface: card.surface,
        input: button(pos2(50.0, 20.0), false),
        time: None,
        modifiers: Modifiers::NONE,
        over: None,
    };
    assert!(handoff.hold(released, |_| Some(&card)).is_some());
}
