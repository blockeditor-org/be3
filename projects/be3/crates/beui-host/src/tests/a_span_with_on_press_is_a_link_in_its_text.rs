use super::*;

#[test]
fn a_span_with_on_press_is_a_link_in_its_text() {
    let _root = crate::reactive::RootScope::new();
    let (mut harness, text, followed) = text_with_link(600.0, false);
    let links: Vec<_> = (harness.accessible().into_iter())
        .filter(|node| node.role() == Role::Link)
        .collect();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].label(), Some("a link of several words"));

    let on = spot_in(&harness, &text, LINK_AT + 3, 2.0);
    let pointed = harness.frame(vec![Input::PointerMoved(on)]);
    assert_eq!(
        pointed.main().window.requests.cursor,
        CursorIcon::PointingHand
    );
    let beside = spot_in(&harness, &text, 3, 2.0);
    let beside = harness.frame(vec![Input::PointerMoved(beside)]);
    assert_eq!(beside.main().window.requests.cursor, CursorIcon::Default);

    harness.click(on);
    assert_eq!(followed.get_untracked(), 1, "a click follows it");
    harness.touch(TouchPhase::Start, on);
    harness.touch(TouchPhase::End, on);
    assert_eq!(followed.get_untracked(), 2, "and a tap");
    harness.click(spot_in(&harness, &text, 3, 2.0));
    assert_eq!(followed.get_untracked(), 2, "but no press beside it");
}
