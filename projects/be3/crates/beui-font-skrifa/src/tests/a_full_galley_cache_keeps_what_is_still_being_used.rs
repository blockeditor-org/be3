use super::*;
use beui_core::font::{Fonts, GALLEY_CACHE_GLYPHS};
use beui_types::FontId;

/// Lays out as many texts of its own as fill the cache once.
fn fill(fonts: &mut Fonts, time: usize) {
    let text = |index: usize| format!("{time} {index:0>54}");
    for index in 0..GALLEY_CACHE_GLYPHS / 64 {
        let layout = beui_types::text::TextLayout::DEFAULT;
        fonts.layout(&text(index), FontId::proportional(14.0), layout, 1.0);
    }
}

#[test]
fn a_full_galley_cache_keeps_what_is_still_being_used() {
    let mut fonts = Fonts::new(SkrifaFonts::default());
    let font = FontId::proportional(14.0);
    let held = fonts.layout("held", font, beui_types::text::TextLayout::DEFAULT, 1.0);

    fill(&mut fonts, 0);
    assert!(
        fonts.layout("held", font, beui_types::text::TextLayout::DEFAULT, 1.0) == held,
        "filling the cache once must not throw away a galley that is still in use"
    );

    fill(&mut fonts, 1);
    fill(&mut fonts, 2);
    assert!(
        fonts.layout("held", font, beui_types::text::TextLayout::DEFAULT, 1.0) != held,
        "a galley nothing has asked for is eventually evicted"
    );
}
