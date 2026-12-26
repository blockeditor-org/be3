use super::*;

#[test]
fn a_back_gesture_catches_a_page_that_slides_in_and_drops_it() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    let caught = stack.left(2).expect("it slides in");
    assert!(caught > 0.0);
    let edge = BackEdge::Left;
    let back = |gesture| vec![Input::Back(gesture)];
    stack.harness.frame(back(BackGesture::Started { edge }));
    let held = stack.left(2).expect("it is held");
    assert!(held > 0.0 && held <= caught, "{caught} then {held}");
    stack.harness.frame(back(BackGesture::Progressed(0.5)));
    assert!(stack.left(2).expect("it is held") > held);
    stack.harness.frame(back(BackGesture::Invoked));
    stack.harness.settle();
    assert_eq!(stack.left(1), Some(0.0));
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
}
