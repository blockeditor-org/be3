use super::*;

#[test]
fn a_finger_held_on_a_text_opens_the_keyboard_dragged_on_or_not() {
    let _root = crate::reactive::RootScope::new();
    for dragged in [0.0, 60.0] {
        let mut text = TouchedText::new("one two three four");
        let at = text.at(0, 8.0);
        text.hold(at);
        if dragged > 0.0 {
            for along in [0.5, 1.0] {
                let to = at + vec2(dragged * along, 0.0);
                text.harness.touch(TouchPhase::Move, to);
            }
        }
        text.harness.touch(TouchPhase::End, at + vec2(dragged, 0.0));
        let Some(Keyboard::Shown { asks }) = text.keyboard() else {
            panic!("dragged by {dragged} it opens no keyboard");
        };
        assert!(asks > 0, "dragged by {dragged}");
    }
}
