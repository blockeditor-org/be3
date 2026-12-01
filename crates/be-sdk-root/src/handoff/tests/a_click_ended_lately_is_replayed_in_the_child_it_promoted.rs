use super::*;

#[test]
fn a_click_ended_lately_is_replayed_in_the_child_it_promoted() {
    let card = child(pos2(100.0, 100.0), (200, 100));
    let within = card.bounds();
    let mut handoff = Handoff::default();
    handoff.settled(Duration::from_millis(1000));
    handoff.heard(&button(pos2(150.0, 120.0), true), Modifiers::NONE);
    handoff.heard(&button(pos2(150.0, 120.0), false), Modifiers::NONE);
    // A press outside it is not its.
    assert_eq!(
        handoff.hand(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(50.0, 50.0)),
            CHILD,
            (200.0, 100.0),
            None
        ),
        None,
        "a press elsewhere is not its"
    );
    handoff.settled(Duration::from_millis(1200));
    // The click ended: nothing goes on to the child, but it hears all of it.
    assert_eq!(
        handoff.hand(within, CHILD, (200.0, 100.0), None),
        Some(None)
    );
    let heard: Vec<Input> = handoff
        .replay(|_| Some(&card), |_| None)
        .into_iter()
        .map(|delivery| delivery.input)
        .collect();
    assert_eq!(
        heard,
        vec![
            Input::PointerMoved(pos2(50.0, 20.0)),
            button(pos2(50.0, 20.0), true),
            button(pos2(50.0, 20.0), false),
        ]
    );
    // Once is all.
    assert!(handoff.replay(|_| Some(&card), |_| None).is_empty());
    // Too late.
    handoff.heard(&button(pos2(150.0, 120.0), true), Modifiers::NONE);
    handoff.heard(&button(pos2(150.0, 120.0), false), Modifiers::NONE);
    handoff.settled(Duration::from_millis(1800));
    handoff.hand(within, CHILD, (200.0, 100.0), None);
    assert!(handoff.replay(|_| Some(&card), |_| None).is_empty());
}
