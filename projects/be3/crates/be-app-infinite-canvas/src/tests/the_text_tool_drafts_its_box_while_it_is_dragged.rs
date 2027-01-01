use super::*;
use be_sdk_beui::beui::Vec2;

#[test]
fn the_text_tool_drafts_its_box_while_it_is_dragged() {
    let mut editor = editor(&[]);
    editor.click("infinite-canvas.dock.tool.Text");
    let start = editor.rect_of("infinite-canvas.canvas").center();
    editor.down(start, PointerButton::Primary);
    editor.hover(start + Vec2::new(120.0, 50.0));

    assert!(
        entities(&editor).is_empty(),
        "the box being drawn out is not written"
    );
    editor.snapshot("the_text_tool_drafts_its_box_while_it_is_dragged");

    editor.hover(start + Vec2::new(200.0, 60.0));
    editor.up(start + Vec2::new(200.0, 60.0), PointerButton::Primary);
    assert!(
        entities(&editor).is_empty(),
        "nothing is written until typed"
    );
    let field = edited_text(&editor).expect("the drafted box is edited once drawn");
    let shown = editor.rect_of(&field).size();
    assert!(
        (shown.x - 200.0).abs() < 1.0 && (shown.y - 60.0).abs() < 1.0,
        "the drafted box is drawn the size it was dragged out, got {shown:?}"
    );

    editor.type_text("Hi");
    let drawn = entities(&editor);
    assert_eq!(drawn.len(), 1, "the first keystroke writes the box");
    assert_eq!(drawn[0].transform().size, CanvasPoint::new(200.0, 60.0));
    assert_eq!(drawn[0].text.to_str_lossy(), "Hi");

    undo(&mut editor);
    assert!(
        entities(&editor).is_empty(),
        "one undo takes the box and its typing away"
    );
}
