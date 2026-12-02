use super::*;
use std::collections::VecDeque;

fn area(x: f32, y: f32) -> Region {
    Region::from(Rect::from_min_size(Pos2::new(x, y), Vec2::splat(10.0)))
}

#[test]
fn a_root_surface_is_drawn_again_only_where_its_texture_missed_damage() {
    // A tab dragged across the root's own surface: each frame damages where it was and is.
    let history: VecDeque<Option<Region>> = VecDeque::from([Some(area(20.0, 0.0))]);
    let now = area(30.0, 0.0);
    assert_eq!(
        repaint(1, Some(now), &history),
        Some(now),
        "a texture presented last frame misses only this frame's damage"
    );
    assert_eq!(
        repaint(2, Some(now), &history),
        Some(now.union(area(20.0, 0.0))),
        "one presented two frames ago misses the frame between too"
    );
    assert_eq!(
        repaint(0, Some(now), &history),
        None,
        "a new texture is drawn whole"
    );
    assert_eq!(
        repaint(3, Some(now), &history),
        None,
        "older than what is remembered"
    );
    assert_eq!(
        repaint(1, None, &history),
        None,
        "a frame damaged everywhere"
    );
    let everything_before: VecDeque<Option<Region>> = VecDeque::from([None]);
    assert_eq!(
        repaint(2, Some(now), &everything_before),
        None,
        "a texture that missed a frame drawn whole"
    );
}
