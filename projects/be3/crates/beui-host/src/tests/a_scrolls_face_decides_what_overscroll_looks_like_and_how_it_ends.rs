use super::*;

#[test]
fn a_scrolls_face_decides_what_overscroll_looks_like_and_how_it_ends() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let shown = StoredCell::new(None::<ScrollOverscrollHandle>);
    let mut harness = pulled_scroll(shown, true, scroll);
    harness.frame(Vec::new());
    let (scroll, overscroll) = (scroll.get(), shown.get().expect("it is placed"));
    let x = harness.rect(scroll).center().x;

    harness.touch(TouchPhase::Start, pos2(x, 20.0));
    harness.touch(TouchPhase::Move, pos2(x, 220.0));
    let held = overscroll.pull.get_untracked();
    assert!(
        held < -150.0 && held >= -200.0,
        "as far as the finger went, not on a band: {held}"
    );
    assert_eq!(overscroll.let_go.get_untracked(), None, "held");
    assert_eq!(harness.document().scroll_offset(scroll), 0.0);
    with_reactive_scope(harness.document_mut(), || overscroll.bring_back.call(0.0));
    assert_eq!(overscroll.pull.get_untracked(), held, "the finger has it");

    harness.touch(TouchPhase::End, pos2(x, 220.0));
    assert!(
        overscroll
            .let_go
            .get_untracked()
            .is_some_and(|speed| speed <= 0.0)
    );
    harness.advance(Duration::from_millis(500));
    harness.frame(Vec::new());
    assert_eq!(
        overscroll.pull.get_untracked(),
        held,
        "the face alone brings it back"
    );
    with_reactive_scope(harness.document_mut(), || overscroll.bring_back.call(-80.0));

    harness.touch(TouchPhase::Start, pos2(x, 100.0));
    harness.touch(TouchPhase::Move, pos2(x, 120.0));
    let caught = overscroll.pull.get_untracked();
    assert!(
        caught < -80.0 && caught >= -100.0,
        "caught where the face had it, it goes on from there: {caught}"
    );
    harness.touch(TouchPhase::End, pos2(x, 120.0));
    with_reactive_scope(harness.document_mut(), || overscroll.bring_back.call(-0.6));
    assert_eq!(overscroll.pull.get_untracked(), -0.6);
    with_reactive_scope(harness.document_mut(), || overscroll.bring_back.call(-0.4));
    assert_eq!(
        overscroll.pull.get_untracked(),
        0.0,
        "too little to show is back"
    );
    assert_eq!(overscroll.let_go.get_untracked(), None);
    harness.settle();
    assert_eq!(harness.document().scroll_offset(scroll), 0.0);
}
