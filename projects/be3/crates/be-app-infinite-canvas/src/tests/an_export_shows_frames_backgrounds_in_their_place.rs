use super::*;
use be_sdk_beui::beui::clipboard::formats;

/// Of the whole canvas, of several things selected and of a frame with another in it.
#[test]
fn an_export_shows_frames_backgrounds_in_their_place() {
    let filled = |mut entity: CanvasEntity, color| {
        entity.style.fill = CanvasFill::Solid;
        entity.style.fill_color = color;
        entity
    };
    let outer = frame(8, CanvasPoint::default(), CanvasPoint::new(300.0, 240.0));
    let mut below = filled(slab(1, CanvasPoint::new(-60.0, 0.0)), colored(250, 0, 0));
    let mut covering = filled(
        frame(9, CanvasPoint::default(), CanvasPoint::new(100.0, 100.0)),
        colored(0, 0, 250),
    );
    let mut above = filled(slab(2, CanvasPoint::new(60.0, 0.0)), colored(0, 250, 0));
    for held in [&mut below, &mut covering, &mut above] {
        held.set_size(CanvasPoint::new(100.0, 80.0));
        held.name_holder(outer.id);
    }
    below.center_at(CanvasPoint::new(-60.0, 0.0));
    covering.center_at(CanvasPoint::default());
    above.center_at(CanvasPoint::new(60.0, 0.0));
    let mut editor = vector_editor(&[outer.clone(), below, covering, above]);
    let png = |editor: &mut BeuiTest<CanvasRoot>, edge: f32| {
        let png = copied_export(editor, "png", formats::PNG);
        let png = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .expect("the export is a readable PNG")
            .into_rgba8();
        assert_eq!(png.width(), ((300.0 + 2.0 * edge) * 2.0) as u32);
        [-90.0, -30.0, 40.0].map(|x: f32| {
            let across = ((x + 150.0 + edge) * 2.0) as u32;
            let [red, green, blue, _] = png.get_pixel(across, png.height() / 2).0;
            [red > 200, green > 200, blue > 200]
        })
    };
    let shown = [
        [true, false, false],
        [false, false, true],
        [false, true, false],
    ];
    assert_eq!(
        png(&mut editor, crate::root::export::PADDING),
        shown,
        "the whole canvas"
    );
    let corner = editor.rect_of("infinite-canvas.canvas").center() - Vec2::new(150.0, 120.0);
    editor.click(corner + Vec2::new(0.0, 60.0));
    assert_eq!(editor.label("infinite-canvas.selection"), "Frame selected");
    assert_eq!(png(&mut editor, 0.0), shown, "the outer frame");
    let svg = copied_export(&mut editor, "svg", "image/svg+xml");
    let svg = String::from_utf8(svg).expect("an SVG is text");
    let place = |color: &str| svg.find(color).expect(color);
    assert!(place("#fa0000") < place("#0000fa"));
    assert!(place("#0000fa") < place("#00fa00"));
}
