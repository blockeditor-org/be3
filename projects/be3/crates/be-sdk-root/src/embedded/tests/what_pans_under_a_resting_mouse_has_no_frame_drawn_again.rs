use super::*;

/// The screens a canvas places pan under a still mouse: each frame tells the one under it where the
/// mouse rests, and is drawn again only as another comes under it, or none.
#[test]
fn what_pans_under_a_resting_mouse_has_no_frame_drawn_again() {
    let (first, second) = (ScreenId(1), ScreenId(2));
    let rested = |y: f32| Input::PointerRested(Pos2::new(4.0, y));
    let mut under = None;
    let mut retells = |screen, input| retells(&mut under, screen, &input);
    assert!(retells(first, rested(0.0)), "it came under the mouse");
    for frame in 1..10 {
        assert!(!retells(first, rested(frame as f32)), "it only moved");
    }
    assert!(retells(first, Input::PointerLeft));
    assert!(retells(second, rested(0.0)));
    assert!(!retells(second, rested(1.0)));
    assert!(!retells(first, Input::PointerLeft), "it was left already");
    assert!(!retells(second, rested(2.0)));
    assert!(retells(second, Input::Focus(true)));
}
