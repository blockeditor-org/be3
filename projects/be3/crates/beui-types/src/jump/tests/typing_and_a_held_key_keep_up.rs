use super::*;
use crate::Key;

#[test]
fn typing_and_a_held_key_keep_up() {
    assert_eq!(KeepsUp::of_key(Key::PageDown, false, false), KeepsUp::No);
    assert_eq!(KeepsUp::of_key(Key::PageDown, true, false), KeepsUp::Held);
    assert_eq!(KeepsUp::of_key(Key::Enter, false, true), KeepsUp::Typing);
    assert_eq!(KeepsUp::of_key(Key::Enter, false, false), KeepsUp::No);
    assert_eq!(KeepsUp::of_key(Key::ArrowDown, false, true), KeepsUp::No);
}
