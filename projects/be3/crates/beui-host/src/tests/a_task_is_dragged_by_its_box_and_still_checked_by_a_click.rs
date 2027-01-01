use super::*;

#[test]
fn a_task_is_dragged_by_its_box_and_still_checked_by_a_click() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("- [ ] one\n- [ ] two\n");
    let (one, below) = (text.marker(0), text.marker(1) + vec2(0.0, 10.0));
    text.harness.click(one);
    assert_eq!(text.text(), "- [x] one\n- [ ] two\n");
    text.harness.down(one, PointerButton::Primary);
    text.harness.hover(one + vec2(0.0, 10.0));
    text.harness.hover(below);
    text.harness.frame(Vec::new());
    text.harness.up(below, PointerButton::Primary);
    text.harness.frame(Vec::new());
    assert_eq!(text.text(), "- [ ] two\n- [x] one\n");
}
