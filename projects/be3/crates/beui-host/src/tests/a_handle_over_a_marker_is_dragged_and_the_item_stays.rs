use super::*;

#[test]
fn a_handle_over_a_marker_is_dragged_and_the_item_stays() {
    let _root = crate::reactive::RootScope::new();
    let source = "plain\n- one\n- two\n";
    let mut text = TouchedText::new(source);
    text.tap(text.at(0, 0.0));
    let handle = pos2(text.marker(1).x, text.handles()[0].y);
    text.hold(handle);
    assert!(text.state.grab().is_some(), "the finger is on the handle");
    let below = text.at(2, 40.0);
    text.harness
        .touch(TouchPhase::Move, handle + vec2(0.0, 12.0));
    text.harness.touch(TouchPhase::Move, below);
    assert!(!text.harness.document().dragging());
    text.harness.touch(TouchPhase::End, below);
    text.harness.frame(Vec::new());
    assert_eq!(text.text(), source);
    assert!(text.state.caret_indices()[0] > 0, "the caret went with it");
}
