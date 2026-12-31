use super::staged::{SIZE, Staged, slab};
use super::what_the_root_window_repaints_is_what_it_shows_drawn_whole::{Presents, layer};
use beui::{Pos2, Rect, pos2, vec2};

/// As a sheet dragged slowly, with a caret or a spinner on it.
#[test]
fn glass_that_moves_between_frames_that_leave_it_alone_redraws_little() {
    for still in [1, 2, 5] {
        let mut staged = Staged::new();
        let size = (60, 60);
        let mut presented = [SIZE, size].map(|size| Presents::new(&staged.gpu, size));
        let page = layer(0, &presented[0], Pos2::ZERO, 1.0);
        let on = layer(1, &presented[1], pos2(60.0, 210.0), 1.0);
        let mut drew = Vec::new();
        for step in 0..60_u32 {
            let moved = step / (still + 1);
            let at = pos2(40.0 + 2.0 * moved as f32, 200.0);
            let sheet = slab(&page, 0, Rect::from_min_size(at, vec2(200.0, 80.0)));
            let shade = (step % 2 * 200) as u8;
            presented[1].present(&staged.gpu, [4, 4, 8, 8], [shade, shade, shade, 255]);
            let layers = vec![page.clone(), sheet, on.clone()];
            drew.push(staged.frame(layers, &presented, 1.0).0);
        }
        let whole = drew.iter().skip(1).filter(|drew| **drew > 0.5).count();
        assert!(
            whole <= 1,
            "with {still} still frames between, they drew {drew:?}"
        );
    }
}
