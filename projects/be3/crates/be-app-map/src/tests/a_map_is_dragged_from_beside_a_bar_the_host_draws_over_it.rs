use super::*;
use be_sdk_beui::beui::{Sides, pos2};

/// What the bars over the map leave clear of its edge shows the map, and answers there.
#[test]
fn a_map_is_dragged_from_beside_a_bar_the_host_draws_over_it() {
    let mut editor = phone(Vec2::new(390.0, 844.0)).beneath(Sides::ZERO.left(80.0));
    serve_tiles(&mut editor);
    editor.settle();
    let clear = editor.content_rect().expect("the map is laid out");
    assert_eq!(clear.left(), 80.0);
    assert_eq!(editor.pan_drags(), 0);
    let beside = pos2(30.0, clear.center().y);
    editor.drag_along(&[beside, beside + Vec2::new(40.0, 30.0)]);
    assert_eq!(editor.pan_drags(), 1, "the map goes with the pointer");
}
