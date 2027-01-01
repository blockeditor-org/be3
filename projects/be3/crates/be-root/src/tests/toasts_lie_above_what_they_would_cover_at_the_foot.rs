use be_lib_geometry::{Rect, pos2};

use crate::foot::foot;

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

#[test]
fn toasts_lie_above_what_they_would_cover_at_the_foot() {
    let stack = rect(100.0, 736.0, 300.0, 784.0);
    let foot = |covered: f32, kept: &[Rect]| foot(800.0, covered, stack, kept);
    let bar = rect(50.0, 744.0, 350.0, 792.0);

    assert_eq!(foot(0.0, &[]), 800.0);
    assert_eq!(foot(300.0, &[]), 500.0, "above a keyboard");
    assert_eq!(foot(0.0, &[bar]), 744.0, "above a bar");
    assert_eq!(
        foot(0.0, &[rect(300.0, 744.0, 350.0, 792.0)]),
        800.0,
        "one beside them is not covered"
    );
    assert_eq!(
        foot(0.0, &[rect(0.0, 690.0, 400.0, 730.0), bar]),
        690.0,
        "above a second that they would cover above the first"
    );
    assert_eq!(
        foot(0.0, &[rect(0.0, 600.0, 400.0, 640.0), bar]),
        744.0,
        "and between two with room for them"
    );
    assert_eq!(
        foot(0.0, &[rect(0.0, 100.0, 400.0, 790.0)]),
        800.0,
        "what fills the window has no room above it"
    );
    assert_eq!(
        foot(500.0, &[rect(0.0, 240.0, 400.0, 290.0)]),
        240.0,
        "a bar above a keyboard that takes most of the window is at the foot"
    );
}
