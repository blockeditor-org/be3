use super::*;
use be_sdk_beui::beui::{Rect, pos2};

fn framed(hidden: bool) -> BeuiTest<CanvasRoot> {
    let mut canvas = vector([frame(
        2,
        CanvasPoint::new(0.0, 0.0),
        CanvasPoint::new(240.0, 160.0),
    )]);
    canvas.grid.hidden = hidden;
    open(&canvas, false, &[])
}

fn painted_by_a_pan(hidden: bool) -> usize {
    let mut editor = framed(hidden);
    let view = Rect::from_min_size(pos2(0.0, 0.0), editor.rect().size());
    look(&mut editor, view.center(), 1.0);
    editor.run();
    look(&mut editor, view.center() + Vec2::new(40.0, 25.0), 1.0);
    editor.step(Vec::new());
    editor.document().performance().latest().work.painted_nodes
}

#[test]
fn frames_hide_the_grid_outside_them_and_keep_a_hairline_outline() {
    let mut editor = framed(false);
    let band = editor.content_rect().expect("the canvas reports its stage");
    for scale in [1.0, 2.0] {
        look(&mut editor, band.center(), scale);
        editor.settle();
        let shown = editor.rect_of(&format!("infinite-canvas.entity.{}", Uuid::from_u128(2)));
        assert!(
            (shown.width() - 244.0 * scale).abs() < 0.5,
            "the frame is drawn at {scale}x, {shown:?}"
        );
        editor.snapshot(&format!(
            "frames_hide_the_grid_outside_them_and_keep_a_hairline_outline_at_{scale}x"
        ));
    }

    assert_eq!(
        painted_by_a_pan(false),
        painted_by_a_pan(true),
        "a pan paints no grid dot again when frames clip the grid"
    );
}
