use super::*;

#[test]
fn an_item_a_finger_carries_is_put_back_by_a_second_finger_or_back() {
    let _root = crate::reactive::RootScope::new();
    let source = "- one\n- two\n- three\n";
    for back in [false, true] {
        let mut text = TouchedText::new(source);
        let (one, below) = (text.marker(0), text.marker(2) + vec2(0.0, 10.0));
        text.hold(one);
        text.harness.touch(TouchPhase::Move, one + vec2(0.0, 20.0));
        text.harness.touch(TouchPhase::Move, below);
        text.harness.frame(Vec::new());
        assert!(text.harness.document().dragging());
        let other = below + vec2(80.0, 40.0);
        match back {
            true => {
                text.harness
                    .frame(vec![Input::Back(beui::BackGesture::Invoked)]);
            }
            false => {
                text.harness.finger(2, TouchPhase::Start, other);
            }
        }
        assert!(!text.harness.document().dragging(), "back: {back}");
        text.harness.touch(TouchPhase::End, below);
        text.harness.frame(Vec::new());
        assert_eq!(text.text(), source);
    }
}
