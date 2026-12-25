use super::*;

#[test]
fn alt_tab_or_a_click_brings_a_full_screen_window_back_in_front() {
    let mut fixture = Fixture::with_windows(&[2, 1]);
    assert!(fixture.press(Modifiers::LOGO, Key::F));
    assert_eq!(fixture.window_rect(1), Some(SCREEN));

    assert!(fixture.press(Modifiers::ALT, Key::Tab));
    let over = fixture.window_rect(2).expect("window 2 shows").center();
    fixture.test.click(over);
    fixture.test.settle();
    assert_eq!(
        fixture.layout.focused(),
        Some(2),
        "the window switched to is in front of the full screen one"
    );

    assert!(fixture.press(Modifiers::ALT, Key::Tab));
    assert_eq!(fixture.window_rect(1), Some(SCREEN), "still full screen");
    fixture.test.click(over);
    fixture.test.settle();
    assert_eq!(
        fixture.layout.focused(),
        Some(1),
        "Alt+Tab brings the full screen window in front again"
    );

    assert!(fixture.press(Modifiers::ALT, Key::Tab));
    assert_eq!(fixture.layout.focused(), Some(2));
    fixture.test.click(pos2(SCREEN.right() - 10.0, 10.0));
    fixture.test.settle();
    fixture.test.click(over);
    fixture.test.settle();
    assert_eq!(
        fixture.layout.focused(),
        Some(1),
        "and so does a click on it"
    );
}
