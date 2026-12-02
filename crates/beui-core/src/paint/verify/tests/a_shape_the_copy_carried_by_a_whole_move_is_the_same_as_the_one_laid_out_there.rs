use super::*;
use beui_types::{Color32, Corners, Rotation, pos2, vec2};

fn line(top: f32) -> Shape {
    Shape::Rect {
        rect: Rect::from_min_max(pos2(54.0, top), pos2(156.39063, top + 1.0)),
        corner_radius: Corners::ZERO,
        stroke_width: 0.0,
        color: Color32::from_rgb(90, 101, 121),
        rotation: Rotation::NONE,
        clip: Rect::from_min_max(pos2(16.0, 0.0), pos2(374.0, 800.0)),
    }
}

/// A strikethrough 8.52 points under a line of text, scrolled up by 98 points: the copy carries
/// it from 599 + 8.52 to 509.52002, where laying it out again puts it at 501 + 8.52, 509.52. The
/// two are one place, which the check takes as unchanged; a place a pixel off is still a change.
#[test]
fn a_shape_the_copy_carried_by_a_whole_move_is_the_same_as_the_one_laid_out_there() {
    let by = vec2(0.0, -98.0);
    let landed = Rect::from_min_max(pos2(16.0, 280.0), pos2(374.0, 702.0));
    let carried = placed_shape(&line(599.0 + 8.52), by, Rect::EVERYTHING);
    let laid_out = line(501.0 + 8.52);
    assert!(
        !carried.same_look(&laid_out),
        "the two places differ in their last bits"
    );
    assert!(moved_same(&carried, &laid_out, landed));
    assert!(!moved_same(&carried, &line(502.0 + 8.52), landed));
}
