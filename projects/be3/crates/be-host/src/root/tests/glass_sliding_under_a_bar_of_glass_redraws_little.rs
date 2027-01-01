use super::staged::{SIZE, Staged, slab};
use super::what_the_root_window_repaints_is_what_it_shows_drawn_whole::{Presents, layer};
use beui::{Pos2, Rect, pos2, vec2};

/// As a small window under a bar, or a page's edge as it slides.
#[test]
fn glass_sliding_under_a_bar_of_glass_redraws_little() {
    let mut staged = Staged::new();
    let presented = [Presents::new(&staged.gpu, SIZE)];
    let page = layer(0, &presented[0], Pos2::ZERO, 1.0);
    for step in 0..20 {
        let at = pos2(40.0 + 5.0 * step as f32, 200.0);
        let sliding = slab(&page, 0, Rect::from_min_size(at, vec2(60.0, 60.0)));
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 40.0));
        let layers = vec![page.clone(), sliding, slab(&page, 1, bar)];
        let (drew, _) = staged.frame(layers, &presented, 1.0);
        assert!(
            step == 0 || drew < 0.3,
            "step {step} drew {drew} of the window"
        );
    }
}
