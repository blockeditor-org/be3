use super::*;
use be_sdk_beui::beui::clipboard::formats;

#[test]
fn an_svg_cuts_a_text_too_long_for_its_box_off_as_a_png_does() {
    let mut full = card();
    full.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(90.0, 60.0),
        0.5,
    ));
    full.text = "Many more words than the box has any room for, all told, to the very end".into();
    let mut fits = card();
    fits.id = Uuid::from_u128(2);
    fits.center_at(CanvasPoint::new(300.0, 0.0));
    fits.text = "Short".into();
    let mut editor = editor(&[full.clone(), fits.clone()]);
    let svg = copied_export(&mut editor, "svg", "image/svg+xml");
    let svg = String::from_utf8(svg).expect("an SVG is text");
    let clip = format!("text-{}", full.id);
    assert!(
        svg.contains(&format!(
            "<clipPath id=\"{clip}\"><rect x=\"-45\" y=\"-30\" width=\"90\" height=\"60\" transform=\"rotate(28.65 0 0)\"/></clipPath>\n<g clip-path=\"url(#{clip})\">\n<text"
        )),
        "{svg}"
    );
    assert!(
        !svg.contains("to the very end"),
        "nothing of what is out of it"
    );
    assert_eq!(svg.matches("<clipPath").count(), 1, "{svg}");

    let mut turned = super::editor(&[full]);
    let png = copied_export(&mut turned, "png", formats::PNG);
    let png = image::load_from_memory(&png).expect("a PNG").into_rgba8();
    let ground = png.get_pixel(1, 1);
    let middle = [png.width() as f32 / 2.0, png.height() as f32 / 2.0];
    for down in 0..6 {
        for along in -30..=30 {
            let (x, y) = (along as f32, 34.0 + down as f32);
            let (sin, cos) = 0.5_f32.sin_cos();
            let at = [x * cos - y * sin, x * sin + y * cos];
            let [x, y] = [0, 1].map(|axis| (middle[axis] + at[axis] * 2.0) as u32);
            assert_eq!(
                png.get_pixel(x, y),
                ground,
                "{down} below it, {along} along"
            );
        }
    }
}
