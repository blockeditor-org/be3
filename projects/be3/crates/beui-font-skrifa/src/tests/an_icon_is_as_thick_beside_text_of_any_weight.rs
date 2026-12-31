use super::*;
use beui_core::icons::ICON_BLOCKS;
use beui_types::{FontFamily, Weight};

#[test]
fn an_icon_is_as_thick_beside_text_of_any_weight() {
    let mut fonts = fonts();
    let drawn = Weight::ALL.map(|weight| {
        let font = FontId::new(20.0, FontFamily::Icons).weight(weight);
        let galley = fonts.layout(ICON_BLOCKS.as_str(), font, TextLayout::DEFAULT, 1.0);
        let image = galley.glyphs()[0].image().expect("an icon draws");
        image.pixels.to_vec()
    });
    assert!(drawn.iter().all(|pixels| *pixels == drawn[0]));
}
