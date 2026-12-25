use super::*;

const DIALOG: u32 = 3;

/// A browser predicts where a finger or a pen goes next as it does for the mouse: what opens there
/// is hovered by nothing.
#[test]
fn where_a_pen_is_predicted_to_go_is_no_mouse_that_rests() {
    let page = canvas_with_editor();
    let over = canvas_with_editor().with(DIALOG, rect(200.0, 200.0, 200.0, 200.0), Some(ROOT));
    let mut router = Router::new(ROOT);
    router.route(&page, Input::PointerMoved(pos2(250.0, 250.0)));
    router.route(&page, touch(1, TouchPhase::Start, 250.0, 250.0));
    router.route(&page, touch(1, TouchPhase::Move, 255.0, 250.0));
    router.route(&page, Input::Predicted(pos2(260.0, 250.0)));
    assert_eq!(router.rest(&over, &[]), vec![], "while the finger is down");
    router.route(&page, touch(1, TouchPhase::End, 255.0, 250.0));
    assert_eq!(router.rest(&over, &[]), vec![], "once it lifted");
}
