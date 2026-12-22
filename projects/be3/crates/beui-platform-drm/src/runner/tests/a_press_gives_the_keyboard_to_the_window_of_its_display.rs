use super::*;

#[test]
fn a_press_gives_the_keyboard_to_the_window_of_its_display() {
    let (first, second) = (display(1, "A", 32), display(2, "B", 48));
    let mut rig = Rig::new(vec![first.clone(), second]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    let beside = rig.matched()[1].1.expect("a window is on it");
    let focused = |rig: &Rig| rig.asked.borrow().focused.clone();
    assert_eq!(focused(&rig), [WindowId::MAIN]);

    // The second display is right of the first, which is 32 points wide.
    let position = pos2(40.0, 10.0);
    rig.session.pressed_at(position);
    rig.session.point(position);
    rig.session.typed(Input::Text("a".into()));
    assert_eq!(focused(&rig), [beside]);
    let heard = std::mem::take(&mut rig.asked.borrow_mut().heard);
    let moved = Input::PointerMoved(pos2(8.0, 10.0));
    assert_eq!(heard, [(beside, moved), (beside, Input::Text("a".into()))]);

    rig.plug(vec![first]);
    assert_eq!(focused(&rig), [WindowId::MAIN]);
}
