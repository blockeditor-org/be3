use super::*;
use beui_core::font::Fonts;
use beui_types::FontId;

/// Each letter lays the whole line out anew, so what is held for the line grows with the square of
/// its length unless what the caches hold is bounded by its size.
#[test]
fn typing_on_a_long_line_holds_no_more_than_the_cache_may() {
    const MOST: isize = 24 << 20;
    let mut fonts = Fonts::new(SkrifaFonts::default());
    let mut line = String::new();
    let mut lay_out = |wrap_width: f32| {
        line.extend("word ".chars().nth(line.len() % 5));
        let layout = beui_types::text::TextLayout {
            wrap_width,
            ..beui_types::text::TextLayout::DEFAULT
        };
        fonts.layout(&line, FontId::proportional(14.0), layout, 1.0);
    };
    lay_out(400.0);
    let before = held_bytes();
    let mut most = 0;
    for _ in 0..2_000 {
        lay_out(400.0);
        most = most.max(held_bytes() - before);
    }
    assert!(
        most < MOST,
        "{most} bytes are held for a line of 2,000 letters"
    );
}
