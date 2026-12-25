use super::*;

const DIALOG: u32 = 3;

#[test]
fn what_is_under_a_resting_mouse_is_left_alone_while_it_presses_or_a_finger_came_since() {
    let page = canvas_with_editor();
    let over = canvas_with_editor().with(DIALOG, rect(200.0, 200.0, 200.0, 200.0), Some(ROOT));
    let mut router = Router::new(ROOT);
    assert_eq!(router.rest(&page, &[]), vec![], "no mouse came yet");

    router.route(&page, Input::PointerMoved(pos2(250.0, 250.0)));
    router.route(&page, press(250.0, 250.0, true));
    assert_eq!(
        router.rest(&over, &[]),
        vec![],
        "the press holds the editor whatever opens over it"
    );
    router.route(&over, press(250.0, 250.0, false));
    assert_eq!(targets(&router.rest(&over, &[])), vec![DIALOG]);

    router.route(&over, touch(1, TouchPhase::Start, 900.0, 900.0));
    router.route(&over, touch(1, TouchPhase::End, 900.0, 900.0));
    router.went(DIALOG);
    assert_eq!(
        router.rest(&page, &[]),
        vec![],
        "a finger's tap leaves no mouse that hovers"
    );
}
