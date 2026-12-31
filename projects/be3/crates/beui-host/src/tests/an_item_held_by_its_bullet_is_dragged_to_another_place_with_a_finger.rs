use super::*;

#[test]
fn an_item_held_by_its_bullet_is_dragged_to_another_place_with_a_finger() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("- one\n- two\n  - under\n- three\n");
    let (two, below) = (text.marker(1), text.marker(3) + vec2(0.0, 10.0));
    text.hold(two);
    text.harness.frame(Vec::new());
    text.harness.touch(TouchPhase::Move, two + vec2(0.0, 20.0));
    text.harness.touch(TouchPhase::Move, below);
    text.harness.frame(Vec::new());
    text.harness.touch(TouchPhase::End, below);
    assert_eq!(text.text(), "- one\n- three\n- two\n  - under\n");
    assert_eq!(text.offers(), [""; 0]);
    assert_eq!(text.state.selection_ranges(), [0..0]);
    assert!(
        !matches!(text.keyboard(), Some(Keyboard::Shown { .. })),
        "nor does the keyboard open"
    );
}
