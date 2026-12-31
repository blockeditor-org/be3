use super::*;

#[test]
fn an_item_carried_is_put_back_by_escape() {
    let _root = crate::reactive::RootScope::new();
    let source = "- one\n- two\n- three\n";
    let mut text = TouchedText::new(source);
    let (one, below) = (text.marker(0), text.marker(2));
    text.harness.down(one, PointerButton::Primary);
    text.harness.hover(one + vec2(0.0, 10.0));
    text.harness.hover(below);
    text.harness.key(Key::Escape, Modifiers::NONE);
    text.harness.up(below, PointerButton::Primary);
    text.harness.frame(Vec::new());
    assert_eq!(text.text(), source);
}
