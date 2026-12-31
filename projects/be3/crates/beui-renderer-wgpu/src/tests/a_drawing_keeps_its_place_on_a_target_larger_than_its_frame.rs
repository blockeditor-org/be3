use super::*;

/// A surface that became narrower may keep its texture, larger than what it shows now: a drawing's
/// own passes place it where the frame has it all the same.
#[test]
fn a_drawing_keeps_its_place_on_a_target_larger_than_its_frame() {
    let mut target = Target::new();
    let red = [255, 0, 0, 255];
    let picture = texture_of(&target, 2, &[red; 4]);
    let drawing = beui_draw::drawing(beui_draw::texture_quad::TextureDraw::new(picture));
    let rect = Rect::from_min_max(pos2(8.0, 8.0), pos2(24.0, 24.0));
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let output = context.run(|context| context.painter().drawing(rect, &drawing));
    let half = SIZE as f32 / 2.0;
    target.renderer.draw_onto(
        &target.device,
        &target.queue,
        output.main(),
        (vec2(half, half), 1.0),
        Repaint::Region {
            region: everything().into(),
            background: Color32::TRANSPARENT,
        },
        &target.texture,
        None,
        None,
    );
    let capture = target.read();
    assert_eq!(capture.pixel(12, 12), red, "it fills its rect");
    assert_eq!(capture.pixel(28, 12), [0, 0, 0, 0], "and nothing beside it");
    assert_eq!(capture.pixel(12, 28), [0, 0, 0, 0], "or below");
}
