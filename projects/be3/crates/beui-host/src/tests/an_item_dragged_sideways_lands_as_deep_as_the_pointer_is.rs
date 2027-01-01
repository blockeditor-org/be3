use super::*;

#[test]
fn an_item_dragged_sideways_lands_as_deep_as_the_pointer_is() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("- one\n- two\n- three\n");
    let three = text.marker(2);
    let drag = |text: &mut TouchedText, to: Pos2| {
        text.harness.hover(three);
        text.harness.down(three, PointerButton::Primary);
        text.harness.hover(three + vec2(8.0, 0.0));
        text.harness.hover(to);
        text.harness.up(to, PointerButton::Primary);
        text.harness.frame(Vec::new());
    };
    drag(&mut text, three + vec2(30.0, 0.0));
    assert_eq!(text.text(), "- one\n- two\n  - three\n");
    text.state
        .execute(beui_text_editor_core::EditorCommand::Undo);
    let one = text.marker(0) + vec2(100.0, 10.0);
    drag(&mut text, one);
    assert_eq!(
        text.text(),
        "- one\n  - three\n- two\n",
        "no deeper than under the one above"
    );
}
