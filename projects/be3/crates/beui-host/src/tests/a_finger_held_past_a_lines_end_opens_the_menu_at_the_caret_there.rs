use super::*;

#[test]
fn a_finger_held_past_a_lines_end_opens_the_menu_at_the_caret_there() {
    let _root = crate::reactive::RootScope::new();
    let (paste, all) = (&["Paste"][..], &["Paste", "Select All"][..]);
    for (written, at, offers) in [("", 0, paste), ("Hello\nthere", 5, all)] {
        let mut text = TouchedText::new(written);
        let past = text.at(0, 200.0);
        text.hold(past);
        text.harness.touch(TouchPhase::End, past);
        assert_eq!(text.state.selection_ranges(), [at..at]);
        assert_eq!(text.offers(), offers);
    }
}
