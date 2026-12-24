use super::*;

#[test]
fn a_middle_press_is_not_handed_to_the_placer() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let middle = |pressed| Input::PointerButton {
        pos: pos2(250.0, 250.0),
        button: PointerButton::Middle,
        pressed,
    };
    router.route(&test, middle(true));
    assert_eq!(router.hand_over(&test, EDITOR, CANVAS), []);
    let released = router.route(&test, middle(false));
    assert_eq!(targets(&released), [EDITOR], "it stays the editor's");
}
