use super::*;

mod a_frame_redrawn_soon_after_in_four_greys_is_reported;
mod a_stroke_that_never_inks_is_reported_and_an_eraser_that_misses_is_not;
mod a_wheels_turns_are_drawn_fast_and_settle_once;
mod frames_drawn_while_the_pen_is_held_are_fast_and_settle_once;
mod pen_latency_counts_the_frames_until_ink_covers_each_sample;
mod work_landing_in_a_later_frame_of_a_stopped_clock_is_drawn_twice;

/// A 40 by 20 cell picture, white but for the black cells listed.
fn picture(black: &[(usize, usize)]) -> Grey {
    let (width, height) = (40, 20);
    let mut pixels = vec![15; width * height];
    for &(x, y) in black {
        pixels[y * width + x] = 0;
    }
    Grey {
        width,
        height,
        pixels,
    }
}

/// A block of cells, `size` on a side, with its corner at `x`, `y`.
fn block(x: usize, y: usize, size: usize) -> Vec<(usize, usize)> {
    (y..y + size)
        .flat_map(|row| (x..x + size).map(move |column| (column, row)))
        .collect()
}

fn drawn(ms: f64, frame: usize) -> Tick {
    Tick {
        ms,
        frame: Some(frame),
        ..Tick::default()
    }
}
