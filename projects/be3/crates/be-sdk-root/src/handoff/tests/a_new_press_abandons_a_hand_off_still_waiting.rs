use super::*;

#[test]
fn a_new_press_abandons_a_hand_off_still_waiting() {
    let card = child(pos2(100.0, 100.0), (200, 100));
    let mut handoff = Handoff::default();
    handoff.heard(&button(pos2(150.0, 120.0), true), Modifiers::NONE);
    handoff.heard(&button(pos2(150.0, 120.0), false), Modifiers::NONE);
    handoff.hand(card.bounds(), CHILD, (800.0, 600.0), None);
    handoff.heard(&button(pos2(160.0, 120.0), true), Modifiers::NONE);
    let pressed = Delivery {
        target: CHILD,
        surface: card.surface,
        input: button(pos2(60.0, 20.0), true),
        time: None,
        modifiers: Modifiers::NONE,
        over: None,
    };
    assert!(
        handoff.hold(pressed, |_| Some(&card)).is_some(),
        "the child hears the new press as the router sends it"
    );
}
