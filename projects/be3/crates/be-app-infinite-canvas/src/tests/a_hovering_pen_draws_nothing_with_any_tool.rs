use super::*;
use be_sdk_beui::beui::Vec2;

#[test]
fn a_hovering_pen_draws_nothing_with_any_tool() {
    let vector = [
        "Pen",
        "Rectangle",
        "Ellipse",
        "Diamond",
        "Arrow",
        "Line",
        "Text",
        "Frame",
        "Eraser",
    ];
    let canvas = Canvas {
        profile: CanvasProfile::Vector,
        ..Canvas::default()
    };
    draws_nothing(open(&canvas, false, &[]), &vector);
    let raster = [
        "pencil",
        "pixel-eraser",
        "fill",
        "eyedropper",
        "replace-color",
        "pixel-line",
        "pixel-rectangle",
        "pixel-ellipse",
    ];
    draws_nothing(open(&raster_canvas(&[]), false, &[]), &raster);
}

fn draws_nothing(mut editor: BeuiTest<CanvasRoot>, tools: &[&str]) {
    let center = editor.rect_of("infinite-canvas.canvas").center();
    for tool in tools {
        editor.click(&format!("infinite-canvas.dock.tool.{tool}"));
        let shapes =
            |editor: &BeuiTest<CanvasRoot>| editor.drawn().expect("the canvas has drawn").shapes();
        editor.pen(PenPhase::Move, center, 0.0);
        let before = shapes(&editor);
        editor.pen(PenPhase::Move, center + Vec2::new(60.0, 40.0), 0.0);
        assert!(shapes(&editor) == before, "{tool} draws at a hovering pen");
    }
}
