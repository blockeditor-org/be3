use super::*;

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
}
