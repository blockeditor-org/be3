use super::*;
use beui_core::font::Fonts;
use beui_text_layout::rich::BREAK_ZONE_EMS;
use beui_types::{FontId, TextLayout};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static HELD: Cell<isize> = const { Cell::new(0) };
}

/// Counts the bytes each thread holds, so a test can bound what a cache keeps.
struct Counting;

// unsafe(memory)
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = HELD.try_with(|held| held.set(held.get() + layout.size() as isize));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let _ = HELD.try_with(|held| held.set(held.get() - layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn held_bytes() -> isize {
    HELD.get()
}

mod a_character_no_font_covers_is_looked_up_once_and_drawn_with_what_is_found;
mod a_colour_bitmap_glyph_is_scaled_to_the_text_in_its_own_colours;
mod a_full_galley_cache_keeps_what_is_still_being_used;
mod a_galley_is_reused_at_every_width_that_breaks_it_the_same_way;
mod a_good_break_inside_the_zone_is_taken;
mod a_long_word_after_a_short_one_breaks_at_the_edge_not_back_at_the_space;
mod a_path_breaks_after_its_punctuation_when_no_space_is_near;
mod a_space_is_measured_once;
mod a_subpixel_phase_never_leaves_its_whole_pixel;
mod a_weight_is_the_fonts_own_where_it_has_one_and_thickened_where_not;
mod a_word_that_fits_stays_on_its_line;
mod a_word_too_long_for_any_line_never_widens_the_text;
mod a_word_too_long_for_the_first_line_breaks_where_its_letters_stop_fitting;
mod a_word_wider_than_the_wrap_width_breaks_between_its_letters;
mod a_wrapped_text_laid_out_at_its_own_width_keeps_its_lines;
mod an_edit_on_the_first_line_leaves_the_lines_below_drawn_as_they_were;
mod an_icon_is_as_thick_beside_text_of_any_weight;
mod emboldening_grows_a_square_by_exactly_the_strength;
mod emboldening_keeps_a_sharp_spike_bounded;
mod emboldening_shrinks_a_counter;
mod every_glyph_draws_inside_the_box_it_is_culled_by;
mod fonts_added_later_redraw_the_text_that_was_missing_them;
mod layered_colour_glyphs_are_drawn_in_their_palette_colours;
mod letters_land_where_their_advances_put_them;
mod replacing_the_fonts_lays_the_text_out_again;
mod spaces_after_the_last_word_that_fits_hang_past_the_edge;
mod typing_on_a_long_line_holds_no_more_than_the_cache_may;

const SIZE: f32 = 14.0;

fn font() -> FontId {
    FontId::proportional(SIZE)
}

fn fonts() -> Fonts {
    Fonts::new(SkrifaFonts::default())
}

fn zone() -> f32 {
    SIZE * BREAK_ZONE_EMS
}

fn width_of(fonts: &mut Fonts, text: &str) -> f32 {
    fonts
        .layout(text, font(), TextLayout::DEFAULT, 1.0)
        .cursor_pos(beui_types::pos2(0.0, 0.0), text.len())
        .x
}

fn lines(fonts: &mut Fonts, text: &str, width: f32) -> Vec<String> {
    let galley = fonts.layout(text, font(), TextLayout::wrapped(width), 1.0);
    galley
        .lines()
        .iter()
        .map(|line| galley.text()[line.range.clone()].to_owned())
        .collect()
}
