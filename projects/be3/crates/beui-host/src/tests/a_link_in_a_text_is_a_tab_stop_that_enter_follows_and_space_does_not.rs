use super::*;

#[test]
fn a_link_in_a_text_is_a_tab_stop_that_enter_follows_and_space_does_not() {
    let _root = crate::reactive::RootScope::new();
    let (mut harness, _text, followed) = text_with_link(600.0, false);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(followed.get_untracked(), 0);
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Space, Modifiers::NONE);
    assert_eq!(followed.get_untracked(), 0);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(followed.get_untracked(), 1);
}
