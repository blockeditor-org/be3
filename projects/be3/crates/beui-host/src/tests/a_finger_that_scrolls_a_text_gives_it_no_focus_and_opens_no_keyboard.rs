use super::*;

#[test]
fn a_finger_that_scrolls_a_text_gives_it_no_focus_and_opens_no_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(60));
    let from = text.at(8, 100.0);
    text.harness.touch(TouchPhase::Start, from);
    for up in [20.0, 40.0, 60.0] {
        let to = from - vec2(0.0, up);
        text.harness.touch(TouchPhase::Move, to);
        assert_eq!(text.keyboard(), None);
    }
    text.harness.touch(TouchPhase::End, from - vec2(0.0, 60.0));
    assert_eq!(text.keyboard(), None);
    text.tap(from);
    assert!(matches!(text.keyboard(), Some(Keyboard::Shown { .. })));
}
