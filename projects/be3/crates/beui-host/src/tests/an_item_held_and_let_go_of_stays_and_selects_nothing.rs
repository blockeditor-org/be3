use super::*;

#[test]
fn an_item_held_and_let_go_of_stays_and_selects_nothing() {
    let _root = crate::reactive::RootScope::new();
    let source = "- one\n- [ ] two\n- three\n";
    let mut text = TouchedText::new(source);
    for line in [0, 1] {
        let marker = text.marker(line);
        text.hold(marker);
        text.harness.touch(TouchPhase::End, marker);
        assert_eq!(text.text(), source);
        assert_eq!(text.offers(), [""; 0]);
        assert_eq!(text.state.selection_ranges(), [0..0]);
    }
    assert!(
        !matches!(text.keyboard(), Some(Keyboard::Shown { .. })),
        "nor does the keyboard open"
    );
}
