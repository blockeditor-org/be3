use super::*;

#[test]
fn a_held_press_waits_for_the_child_to_take_its_new_size() {
    let card = child(pos2(100.0, 100.0), (200, 100));
    let mut handoff = Handoff::default();
    handoff.heard(&button(pos2(150.0, 120.0), true), Modifiers::NONE);
    handoff.heard(&Input::PointerMoved(pos2(160.0, 120.0)), Modifiers::NONE);
    // Still held: it goes on to the child, which takes its placer's frame.
    assert_eq!(
        handoff.hand(card.bounds(), CHILD, (800.0, 600.0), None),
        Some(Some(Pointer::Mouse))
    );
    assert!(handoff.replay(|_| Some(&card), |_| None).is_empty(), "not drawn at its new size yet");
    // What the router sends it meanwhile waits behind the replay, in the window's points.
    let moved = Delivery {
        target: CHILD,
        surface: card.surface,
        input: Input::PointerMoved(pos2(70.0, 20.0)),
        time: None,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(handoff.hold(moved, |_| Some(&card)), None);
    let frame = child(pos2(0.0, 0.0), (800, 600));
    let heard: Vec<Input> = handoff
        .replay(|_| Some(&frame), |_| None)
        .into_iter()
        .map(|delivery| delivery.input)
        .collect();
    assert_eq!(
        heard,
        vec![
            Input::PointerMoved(pos2(150.0, 120.0)),
            button(pos2(150.0, 120.0), true),
            Input::PointerMoved(pos2(160.0, 120.0)),
            Input::PointerMoved(pos2(170.0, 120.0)),
        ]
    );
}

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
        handoff.replay(|_| Some(&frame), |_| Some(before)).is_empty(),
        "drawn at its new size, but with the view it had"
    );
    let after = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0));
    assert_eq!(handoff.replay(|_| Some(&frame), |_| Some(after)).len(), 2);
}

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
    };
    assert!(
        handoff.hold(pressed, |_| Some(&card)).is_some(),
        "the child hears the new press as the router sends it"
    );
}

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
    };
    assert!(handoff.hold(released, |_| Some(&card)).is_some());
}
