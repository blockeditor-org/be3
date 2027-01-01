use super::*;
use be_sdk_beui::beui::native::Shape;

/// The frame is in one that was moved, and holds nothing yet that would have it a plane.
#[test]
fn a_text_box_begun_in_an_empty_frame_shows_where_it_was_pressed() {
    let mut outer = frame(9, CanvasPoint::default(), CanvasPoint::new(300.0, 300.0));
    outer.center_at(CanvasPoint::new(-60.0, 10.0));
    let mut inner = self::frame(10, CanvasPoint::default(), CanvasPoint::new(200.0, 200.0));
    inner.name_holder(outer.id);
    let mark = slab(1, CanvasPoint::new(200.0, 0.0));
    let mut editor = vector_editor(&[outer, inner.clone(), mark.clone()]);
    let at = on_screen(&editor, &mark)(-100.0, -50.0);

    editor.click("infinite-canvas.dock.tool.Text");
    editor.click(at);
    let field = edited_text(&editor).expect("a text box is begun");
    let begun = editor.rect_of(&field);
    assert!(
        begun.expand(12.0).contains(at),
        "pressed at {at:?}, it shows at {begun:?}"
    );
    let mut shapes = Vec::new();
    for layer in editor.drawn().unwrap().layers.iter() {
        layer.flatten(&mut shapes);
    }
    let caret = shapes.iter().any(|shape| {
        let Shape::Rect { rect, clip, .. } = shape else {
            return false;
        };
        let seen = rect.intersect(*clip);
        rect.width() < 4.0 && begun.expand(2.0).contains_rect(*rect) && seen.is_positive()
    });
    assert!(caret, "its caret is seen");

    editor.type_text("Hi");
    assert_eq!(edited_text(&editor), Some(field.clone()));
    let written = editor.rect_of(&field);
    assert!((written.min - begun.min).length() < 1.0);
    let text = entities(&editor);
    let text = text.iter().find(|held| held.shape == CanvasShape::Text);
    assert_eq!(text.unwrap().holder(), Some(inner.id));
}
