use super::*;

#[test]
fn super_arrows_snap_maximize_and_restore_the_focused_window() {
    let mut fixture = Fixture::with_windows(&[1, 2]);
    let floating = fixture.window_rect(2).expect("window 2 shows");

    assert!(fixture.press(Modifiers::LOGO, Key::ArrowLeft));
    fixture.layout.show(&1);
    fixture.test.settle();
    assert!(fixture.press(Modifiers::LOGO, Key::ArrowRight));
    let left = fixture.window_rect(2).expect("window 2 shows");
    let right = fixture.window_rect(1).expect("window 1 shows");
    assert!(
        left.left() < 16.0 && SCREEN.right() - right.right() < 16.0,
        "the windows reach the display's sides: {left:?} {right:?}"
    );
    assert!(
        left.right() <= right.left() && right.left() - left.right() < 16.0,
        "and meet in the middle: {left:?} {right:?}"
    );
    fixture.wait(300);
    fixture.test.snapshot("two_windows_snapped_side_by_side");

    assert!(fixture.press(Modifiers::LOGO, Key::ArrowUp));
    let maximized = fixture.window_rect(1).expect("window 1 shows");
    assert!(
        maximized.left() < 16.0 && maximized.width() > 1.9 * right.width(),
        "Super+Up fills what the bars leave: {maximized:?}"
    );
    assert!(
        !fixture.press(Modifiers::LOGO, Key::ArrowUp),
        "a maximized window leaves Super+Up alone"
    );

    assert!(fixture.press(Modifiers::LOGO, Key::ArrowDown));
    let restored = fixture.window_rect(1).expect("window 1 shows");
    assert_eq!(
        restored.size(),
        floating.size(),
        "Super+Down puts it back as it was before it was snapped"
    );
    assert!(fixture.press(Modifiers::LOGO, Key::ArrowDown));
    assert!(
        fixture.window_rect(1).is_none(),
        "Super+Down on a window that is not snapped hides it"
    );
    assert_eq!(
        fixture.layout.focused(),
        Some(2),
        "and focuses the one used before"
    );
    assert!(fixture.press(Modifiers::LOGO, Key::ArrowRight));
    assert_eq!(
        fixture.window_rect(2),
        Some(floating),
        "Super+Right on a window snapped left puts it back where it was"
    );
}
