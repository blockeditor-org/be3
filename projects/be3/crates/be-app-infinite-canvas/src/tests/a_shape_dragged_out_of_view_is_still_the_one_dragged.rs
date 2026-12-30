use super::*;
use be_sdk_beui::beui::{Input, PointerButton, Rect, pos2};

/// Held, the view moves until the shape is far out of it, and then back over the drop.
#[test]
fn a_shape_dragged_out_of_view_is_still_the_one_dragged() {
    let mut shape = placed(1, CanvasShape::Rectangle, CanvasPoint::default());
    shape.style.fill = CanvasFill::Solid;
    let id = shape.id;
    let mut editor = editor(&[shape]);
    let shown = format!("infinite-canvas.entity.{id}");
    let from = editor.rect_of(&shown).center();
    let to = from + Vec2::new(60.0, 40.0);
    editor.down(from, PointerButton::Primary);
    editor.step(vec![Input::PointerMoved(to)]);
    let moved = entities(&editor)[0].transform().center;
    assert!(moved.x > 0.0, "the drag began");

    let size = editor.rect().size();
    editor.set_view(Rect::from_min_size(pos2(0.0, 90_000.0), size), 1.0);
    editor.run();
    let away = to + Vec2::new(10.0, 0.0);
    editor.step(vec![Input::PointerMoved(away)]);
    let far = entities(&editor)[0].transform().center;
    editor.up(away, PointerButton::Primary);
    editor.settle();
    assert_eq!(
        entities(&editor)[0].transform().center,
        far,
        "let go of there"
    );
    editor.set_view(Rect::from_min_size(pos2(0.0, 0.0), size), 1.0);
    editor.run();
    undo(&mut editor);
    assert_eq!(
        entities(&editor)[0].transform().center,
        CanvasPoint::default(),
        "one step undoes the whole drag"
    );
    assert!(editor.shown(&shown));
}
