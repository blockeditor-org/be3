use super::*;
use beui_core::font::Fonts;
use beui_types::FontId;

/// The most bytes held while `typed` is typed over and over, up to 2,000 letters in one line.
fn most_held(typed: &str) -> isize {
    let mut fonts = Fonts::new(SkrifaFonts::default());
    let layout = beui_types::text::TextLayout {
        wrap_width: 400.0,
        ..beui_types::text::TextLayout::DEFAULT
    };
    let mut line = String::new();
    let mut before = None;
    let mut most = 0;
    for letter in typed.chars().cycle().take(2_000) {
        line.push(letter);
        fonts.layout(&line, FontId::proportional(14.0), layout, 1.0);
        let before = *before.get_or_insert_with(held_bytes);
        most = most.max(held_bytes() - before);
    }
    most
}

/// Each letter lays the whole line out anew, so what is held for the line grows with the square of
/// its length unless what the caches hold is bounded by its size. Blanks draw nothing, and take
/// room all the same.
#[test]
fn typing_on_a_long_line_holds_no_more_than_the_cache_may() {
    const MOST: isize = 24 << 20;
    for typed in ["word ", " "] {
        let most = most_held(typed);
        assert!(
            most < MOST,
            "{most} bytes are held for a line of {typed:?} over and over"
        );
    }
}
