use super::staged::{SIZE, Staged, slab};
use super::what_the_root_window_repaints_is_what_it_shows_drawn_whole::{Presents, layer};
use beui::{Pos2, Rect, pos2, vec2};

/// A window is drawn at its new size or scale before the next frame lays its layers for it.
#[test]
fn glass_drawn_at_another_scale_shows_nothing_kept_at_the_one_before() {
    let [kept, anew] = [false, true].map(|forgets| {
        let mut staged = Staged::new();
        let presented = [Presents::new(&staged.gpu, SIZE)];
        let page = layer(0, &presented[0], Pos2::ZERO, 1.0);
        let layers = |step: u32| {
            let at = pos2(40.0, 200.0 - 5.0 * step as f32);
            let sheet = slab(&page, 0, Rect::from_min_size(at, vec2(200.0, 80.0)));
            vec![page.clone(), sheet]
        };
        for step in 0..8 {
            staged.frame(layers(step), &presented, 1.0);
        }
        if forgets {
            staged.forget();
        }
        staged.frame(layers(8), &presented, 0.75);
        staged.pixels()
    });
    let apart = kept
        .iter()
        .zip(&anew)
        .filter(|(kept, anew)| kept.abs_diff(**anew) > 2);
    assert_eq!(apart.count(), 0, "bytes of {} differ", kept.len());
}
