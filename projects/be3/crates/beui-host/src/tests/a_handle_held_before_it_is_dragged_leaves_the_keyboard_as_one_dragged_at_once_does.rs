use super::*;

#[test]
fn a_handle_held_before_it_is_dragged_leaves_the_keyboard_as_one_dragged_at_once_does() {
    let _root = crate::reactive::RootScope::new();
    for held in [false, true] {
        let mut text = TouchedText::new("one two three four");
        let word = text.at(0, 40.0);
        text.hold(word);
        text.harness.touch(TouchPhase::End, word);
        let before = text.keyboard();
        let handle = text.handles()[1];
        match held {
            true => text.hold(handle),
            false => {
                text.harness.advance(Duration::from_millis(400));
                text.harness.touch(TouchPhase::Start, handle);
            }
        }
        for along in [20.0, 40.0] {
            let to = handle + vec2(along, 0.0);
            text.harness.touch(TouchPhase::Move, to);
        }
        text.harness
            .touch(TouchPhase::End, handle + vec2(40.0, 0.0));
        assert!(text.state.selection_ranges()[0].end > 7, "it was dragged");
        assert_eq!(text.keyboard(), before, "held: {held}");
    }
}
