use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_frame_exports_what_it_holds_clipped_to_it() {
    let filled = |id, center, color, holder: Option<Uuid>| {
        let mut slab = slab(id, center);
        slab.set_size(CanvasPoint::new(60.0, 60.0));
        slab.center_at(center);
        slab.style.fill = CanvasFill::Solid;
        slab.style.fill_color = color;
        if let Some(holder) = holder {
            slab.name_holder(holder);
        }
        slab
    };
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut inner = self::frame(
        10,
        CanvasPoint::new(-60.0, 60.0),
        CanvasPoint::new(80.0, 70.0),
    );
    inner.name_holder(frame.id);
    let over_the_edge = CanvasPoint::new(40.0, 0.0);
    let mut crossing = self::frame(
        11,
        CanvasPoint::new(-120.0, -80.0),
        CanvasPoint::new(60.0, 60.0),
    );
    crossing.style.fill = CanvasFill::None;
    let mut editor = vector_editor(&[
        filled(4, CanvasPoint::new(-60.0, -60.0), colored(9, 9, 9), None),
        frame.clone(),
        filled(1, over_the_edge, colored(250, 0, 0), Some(frame.id)),
        inner.clone(),
        filled(
            2,
            inner.transform().center,
            colored(0, 250, 0),
            Some(inner.id),
        ),
        filled(3, CanvasPoint::new(-120.0, 0.0), colored(0, 0, 250), None),
        crossing.clone(),
        filled(
            5,
            crossing.transform().center,
            colored(0, 0, 250),
            Some(crossing.id),
        ),
    ]);
    editor.click(editor.rect_of("infinite-canvas.canvas").center() + Vec2::new(-160.0, -50.0));

    let mut dialog = export_dialog(&mut editor, "png");
    assert_eq!(
        dialog.label("export.note"),
        "2 things lie on this frame without being in it, and are left out."
    );
    dialog.snapshot("a_frame_exports_what_it_holds_clipped_to_it");
    let exported = copied_export(&mut editor, "png", formats::PNG);
    editor.key(Key::C, Modifiers::CTRL);
    let [copied] = &editor.take_copied(formats::PNG)[..] else {
        panic!("copied once");
    };
    for png in [&exported, &copied.data[..]] {
        shows_the_frame(png);
    }
}

fn shows_the_frame(png: &[u8]) {
    let png = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .expect("the export is a readable PNG")
        .into_rgba8();
    assert_eq!(png.dimensions(), (400, 400), "the frame at twice its size");
    // Of the canvas, in the frame's own pixels.
    let shown = |x: f32, y: f32| {
        let [red, green, blue, _] = png
            .get_pixel(((x + 160.0) * 2.0) as u32, ((y + 100.0) * 2.0) as u32)
            .0;
        [red > 200, green > 200, blue > 200]
    };
    assert_eq!(shown(30.0, 0.0), [true, false, false]);
    assert_eq!(
        shown(-60.0, 60.0),
        [false, true, false],
        "held a level deeper"
    );
    assert_eq!(shown(-120.0, 0.0), [false; 3], "over it, but not in it");
}
