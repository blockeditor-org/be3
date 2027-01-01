use super::staged::{SIZE, Staged, slab};
use super::what_the_root_window_repaints_is_what_it_shows_drawn_whole::{Presents, layer};
use beui::{Pos2, Rect, pos2, vec2};

/// A sheet dragged over a still page draws its glass alone, and a list scrolled on a sheet that
/// rests not even that.
#[test]
fn glass_that_goes_on_moving_or_resting_draws_nothing_under_it() {
    let mut staged = Staged::new();
    let mut presented = [SIZE, (60, 60)].map(|size| Presents::new(&staged.gpu, size));
    let page = layer(0, &presented[0], Pos2::ZERO, 1.0);
    let list = layer(1, &presented[1], pos2(60.0, 210.0), 1.0);
    let sheet = |step: u32| {
        let at = pos2(40.0 + 4.0 * step.min(20) as f32, 200.0);
        slab(&page, 0, Rect::from_min_size(at, vec2(200.0, 80.0)))
    };
    for step in 0..40 {
        let shade = (step % 2 * 200) as u8;
        presented[1].present(&staged.gpu, [4, 4, 8, 8], [shade, shade, shade, 255]);
        let layers = vec![page.clone(), sheet(step), list.clone()];
        let (under, glass) = staged.frame(layers, &presented, 1.0);
        match step {
            7..=20 => {
                assert_eq!(under, 0.0, "step {step}, as it moves");
                assert!(glass > 0.0, "step {step}, as it moves");
            }
            27.. => assert_eq!((under, glass), (0.0, 0.0), "step {step}, as it rests"),
            _ => {}
        }
    }
}
