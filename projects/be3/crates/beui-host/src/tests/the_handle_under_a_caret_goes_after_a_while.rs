use super::*;

#[test]
fn the_handle_under_a_caret_goes_after_a_while() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("Hello there");
    let start = text.at(0, 0.0);
    text.tap(start);
    text.harness.advance(Duration::from_secs(3));
    assert_eq!(text.handles().len(), 1);
    text.tap(start);
    text.harness.advance(Duration::from_secs(3));
    assert_eq!(text.handles().len(), 1, "another tap keeps it");
    text.harness.advance(Duration::from_secs(2));
    assert_eq!(text.handles().len(), 0);

    text.hold(start);
    text.harness.touch(TouchPhase::End, start);
    text.harness.advance(Duration::from_secs(9));
    assert_eq!(text.handles().len(), 2, "a selection keeps its two");
}
