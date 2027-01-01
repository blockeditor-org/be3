use super::*;

#[test]
fn a_finger_held_on_a_link_in_a_text_selects_its_word_and_does_not_follow_it() {
    let _root = crate::reactive::RootScope::new();
    let (mut harness, text, followed) = text_with_link(600.0, true);
    let on = spot_in(&harness, &text, LINK_AT + 3, 1.0);
    harness.touch(TouchPhase::Start, on);
    harness.advance(Duration::from_secs(1));
    harness.frame(Vec::new());
    harness.touch(TouchPhase::End, on);
    assert_eq!(followed.get_untracked(), 0);
    let copied = harness.frame(pressed_with(Key::C, Modifiers::CTRL));
    assert_eq!(copied.copied_text().as_deref(), Some("link"));
}
