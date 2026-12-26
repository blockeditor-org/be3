use super::*;

#[test]
fn super_shift_arrows_move_the_focused_window_to_the_next_display() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[2]);
    let was = fixture.window_rect(2).expect("the window shows");
    assert!(SCREEN.contains_rect(was));

    assert!(fixture.press(shifted(Modifiers::LOGO), Key::ArrowRight));
    let moved = fixture.window_rect(2).expect("the window shows");
    assert!(
        BESIDE.contains_rect(moved),
        "Super+Shift+Right moves the window onto the next display: {moved:?}"
    );
    assert_eq!(moved.size(), was.size(), "at the size it was");
    assert!(
        moved.bottom() <= fixture.test.rect_of("bar.1").top(),
        "above that display's own bar: {moved:?}"
    );
    fixture.wait(300);
    fixture.test.snapshot("a_window_on_the_second_display");

    assert!(fixture.press(Modifiers::LOGO, Key::ArrowLeft));
    let snapped = fixture.window_rect(2).expect("the window shows");
    assert!(
        BESIDE.contains_rect(snapped) && snapped.left() - BESIDE.left() < 16.0,
        "snapping keeps to the display the window is on: {snapped:?}"
    );

    assert!(fixture.press(shifted(Modifiers::LOGO), Key::ArrowLeft));
    let back = fixture.window_rect(2).expect("the window shows");
    assert!(
        SCREEN.contains_rect(back) && back.left() < 16.0 && back.width() > snapped.width(),
        "a snapped window moved to another display is snapped there too: {back:?}"
    );
    assert!(fixture.press(Modifiers::LOGO, Key::ArrowDown));
    let restored = fixture.window_rect(2).expect("the window shows");
    assert!(
        SCREEN.contains_rect(restored) && restored.size() == was.size(),
        "and restored there, it is as it was before it was snapped: {restored:?}"
    );
}
