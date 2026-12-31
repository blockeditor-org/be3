use super::*;
use be_sdk_beui::beui::native::line_height;
use be_type_infinite_canvas::CanvasTextStyle;

/// The lines of an SVG are not rounded to the pixels of any screen.
#[test]
fn a_long_text_is_as_high_in_an_svg_as_its_lines_are() {
    const LINES: usize = 30;
    let mut note = shaped(Uuid::from_u128(1), CanvasShape::Text);
    note.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(200.0, 1500.0),
        0.0,
    ));
    note.text_style = CanvasTextStyle {
        line_height: 1.27,
        ..CanvasTextStyle::default()
    };
    note.text = vec!["A line"; LINES].join("\n").as_str().into();
    let mut editor = editor(std::slice::from_ref(&note));
    let svg = copied_export(&mut editor, "svg", "image/svg+xml");
    let svg = String::from_utf8(svg).expect("an SVG is text");
    let tops: Vec<f32> = svg
        .split("<tspan ")
        .skip(1)
        .filter_map(|line| line.split("y=\"").nth(1)?.split('"').next()?.parse().ok())
        .collect();
    assert_eq!(tops.len(), LINES, "{svg}");
    let apart = line_height(note.style.text_size.px()) * 1.27;
    let high = tops[LINES - 1] - tops[0];
    let wanted = apart * (LINES - 1) as f32;
    assert!((high - wanted).abs() < 4.0, "{high} rather than {wanted}");
}
