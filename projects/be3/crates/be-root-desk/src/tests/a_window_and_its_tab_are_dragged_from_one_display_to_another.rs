use super::*;

#[test]
fn a_window_and_its_tab_are_dragged_from_one_display_to_another() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[2, 3]);
    let was = fixture.window_rect(3).expect("the window shows");
    let by = vec2(BESIDE.left() - was.left() + 200.0, 60.0);
    let grip = pos2(was.right() - 60.0, was.top() - 16.0);
    fixture.test.drag(grip, grip + by);
    fixture.test.settle();
    let moved = fixture.window_rect(3).expect("the window shows");
    assert!(
        BESIDE.contains_rect(moved) && moved.size() == was.size(),
        "dragged by its bar, the window goes onto the second display: {moved:?}"
    );
    let on = fixture
        .layout
        .window_place(&3)
        .and_then(|place| place.display());
    assert_eq!(on, Some(1));

    let grip = pos2(moved.right() - 60.0, moved.top() - 16.0);
    fixture.test.drag(grip, grip + vec2(0.0, 400.0));
    fixture.test.settle();
    let lowest = fixture.window_rect(3).expect("the window shows");
    let bar = fixture.test.rect_of("bar.1");
    assert!(
        lowest.top() - 16.0 < bar.top() && lowest.bottom() > bar.top(),
        "dragged into that display's bar it hangs beneath it, its grip above: {lowest:?} {bar:?}"
    );
    let grip = pos2(lowest.right() - 60.0, lowest.top() - 16.0);
    fixture
        .test
        .drag(grip, grip + vec2(0.0, moved.top() - lowest.top()));
    fixture.test.settle();
    assert_eq!(fixture.window_rect(3), Some(moved));

    assert!(fixture.hold(Modifiers::ALT, Key::Tab));
    let switcher = fixture.test.rect_of("dock.switch");
    assert!(
        BESIDE.contains_rect(switcher),
        "the switcher shows whole on the focused window's display: {switcher:?}"
    );
    assert!(fixture.press(Modifiers::ALT, Key::Escape));

    let stays = fixture.window_rect(2).expect("the window shows");
    let tab = pos2(stays.left() + 40.0, stays.top() - 16.0);
    let onto = pos2(moved.left() + 220.0, moved.top() - 16.0);
    fixture.test.drag(tab, onto);
    fixture.test.settle();
    assert!(
        fixture
            .window_rect(2)
            .is_some_and(|rect| BESIDE.contains_rect(rect))
            && fixture.window_rect(3).is_none(),
        "a tab dropped on its bar joins it there, in front"
    );
}
