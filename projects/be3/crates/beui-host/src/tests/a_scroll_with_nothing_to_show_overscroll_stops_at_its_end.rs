use super::*;

#[test]
fn a_scroll_with_nothing_to_show_overscroll_stops_at_its_end() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let shown = StoredCell::new(None::<ScrollOverscrollHandle>);
    let mut harness = pulled_scroll(shown, false, scroll);
    harness.frame(Vec::new());
    let scroll = scroll.get();
    let x = harness.rect(scroll).center().x;
    harness.touch(TouchPhase::Start, pos2(x, 20.0));
    harness.touch(TouchPhase::Move, pos2(x, 220.0));
    harness.touch(TouchPhase::Move, pos2(x, 180.0));
    assert_eq!(harness.document().scroll_offset(scroll), 40.0);
}
