use super::*;
use be_sdk_beui::beui::{Rect, pos2};

#[test]
fn a_block_picker_opened_at_a_point_of_the_canvas_moves_with_it() {
    let mut canvas = vector(vec![card()]);
    canvas.grid.hidden = true;
    let mut editor = open(&canvas, false, &[]);
    let view = Rect::from_min_size(pos2(0.0, 0.0), editor.rect().size());
    look(&mut editor, view.center(), 1.0);
    editor.run();

    let middle = editor.rect_of("infinite-canvas.canvas").center();
    editor.run_action("canvas.add.block");
    editor.run();
    editor.show_picker(Vec2::new(240.0, 160.0), false);
    editor.settle();
    let picker =
        |editor: &BeuiTest<CanvasRoot>| editor.placed_picker().expect("a picker is open").rect.min;
    let opened = picker(&editor);
    assert!(
        (opened - middle).length() < 40.0,
        "the picker {opened:?} opens in the middle, {middle:?}, where the block goes"
    );

    let card = |editor: &BeuiTest<CanvasRoot>| {
        let id = format!("infinite-canvas.entity.{}", Uuid::from_u128(1));
        editor.rect_of(&id).min
    };
    let shown = card(&editor);
    look(&mut editor, view.center() + Vec2::new(40.0, 25.0), 1.0);
    editor.settle();
    let by = card(&editor) - shown;
    assert!(by.length() > 40.0, "the canvas panned");
    assert_eq!(
        picker(&editor),
        opened + by,
        "the picker stays at its point of the canvas as the canvas pans"
    );
}
