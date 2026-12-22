use super::*;

#[test]
fn a_carry_put_down_leaves_what_it_was_over() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    router.route(&test, press(250.0, 250.0, true));
    router.start_drag(&test, EDITOR, Pointer::Mouse);
    router.route(&test, Input::PointerMoved(pos2(150.0, 150.0)));

    assert_eq!(
        router.put_down(),
        vec![Routed::Drag {
            target: CANVAS,
            drag: Drag::Left,
        }]
    );
    assert!(!router.carrying());
    assert!(router.put_down().is_empty(), "nothing is carried any more");
}
