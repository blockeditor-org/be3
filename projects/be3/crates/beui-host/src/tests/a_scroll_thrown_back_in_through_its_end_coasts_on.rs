use super::*;

#[test]
fn a_scroll_thrown_back_in_through_its_end_coasts_on() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let shown = StoredCell::new(None::<ScrollOverscrollHandle>);
    let mut harness = pulled_scroll(shown, true, scroll);
    harness.frame(Vec::new());
    let (scroll, overscroll) = (scroll.get(), shown.get().expect("it is placed"));
    let x = harness.rect(scroll).center().x;
    harness.touch(TouchPhase::Start, pos2(x, 20.0));
    harness.touch(TouchPhase::Move, pos2(x, 150.0));
    harness.advance(Duration::from_millis(200));
    for step in 1..=5 {
        harness.touch(TouchPhase::Move, pos2(x, 150.0 - step as f32 * 16.0));
    }
    assert!(overscroll.pull.get_untracked() < 0.0);
    harness.touch(TouchPhase::End, pos2(x, 70.0));
    assert_eq!(
        overscroll.let_go.get_untracked(),
        None,
        "nothing is left to the face"
    );
    harness.settle();
    assert_eq!(overscroll.pull.get_untracked(), 0.0);
    assert!(harness.document().scroll_offset(scroll) > 0.0);
}
