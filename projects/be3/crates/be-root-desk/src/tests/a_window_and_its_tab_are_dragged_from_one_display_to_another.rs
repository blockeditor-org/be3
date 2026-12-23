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
