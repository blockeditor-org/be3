use super::*;
use beui_types::{FontFamily, FontId, TextLayout, Weight};

/// How wide `text` is, and how much ink it has, at each weight.
fn at_each_weight(family: FontFamily) -> Vec<(f32, u32)> {
    let mut fonts = fonts();
    let text = "minimum";
    let mut at = |weight| {
        let font = FontId::new(20.0, family).weight(weight);
        let galley = fonts.layout(text, font, TextLayout::DEFAULT, 1.0);
        let coverage = |glyph: &beui_text_layout::Glyph| -> u32 {
            let image = glyph.image().expect("a letter draws");
            image.pixels.iter().map(|&pixel| u32::from(pixel)).sum()
        };
        let ink = galley.glyphs().iter().map(coverage).sum();
        let end = galley.cursor_pos(beui_types::pos2(0.0, 0.0), text.len());
        (end.x, ink)
    };
    Weight::ALL.into_iter().map(&mut at).collect()
}

#[test]
fn a_weight_is_the_fonts_own_where_it_has_one_and_thickened_where_not() {
    let inter = at_each_weight(FontFamily::Proportional);
    for pair in inter.windows(2) {
        assert!(
            pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1,
            "each weight of Inter is wider and has more ink than the one before: {inter:?}"
        );
    }
    let hack = at_each_weight(FontFamily::Monospace);
    assert!(
        hack.iter().all(|(width, _)| *width == hack[0].0),
        "a thickened font keeps its advances: {hack:?}"
    );
    assert_eq!(hack[0], hack[1], "a font with no medium shows its regular");
    assert!(
        hack[1].1 < hack[2].1,
        "text to be heavy is thickened: {hack:?}"
    );
    assert_eq!(hack[2], hack[3], "a font is thickened by one amount");
}
