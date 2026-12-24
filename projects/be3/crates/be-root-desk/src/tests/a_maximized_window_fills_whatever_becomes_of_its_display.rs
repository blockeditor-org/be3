use super::*;

#[test]
fn a_maximized_window_fills_whatever_becomes_of_its_display() {
    const LARGER: Rect = Rect::from_min_max(Pos2::new(800.0, 0.0), Pos2::new(2000.0, 900.0));
    let mut fixture = Fixture::on(&[SCREEN, LARGER], &[2]);
    let was = fixture.window_rect(2).expect("the window shows");
    assert!(fixture.press(shifted(Modifiers::LOGO), Key::ArrowRight));
    assert!(fixture.press(Modifiers::LOGO, Key::ArrowUp));
    let fills = |fixture: &mut Fixture, display: Rect, bar: &str| {
        let filled = fixture.window_rect(2).expect("the window shows");
        let bar = fixture.test.rect_of(bar).top();
        let beside = (filled.left() - display.left()).max(display.right() - filled.right());
        assert!(
            display.contains_rect(filled)
                && beside < 16.0
                && (0.0..32.0).contains(&(bar - filled.bottom())),
            "it fills what the bar leaves of its display: {filled:?} {display:?} {bar}"
        );
    };
    fills(&mut fixture, LARGER, "bar.1");
    fixture
        .test
        .snapshot("a_window_maximized_on_a_larger_second_display");

    fixture.show_on([(0, SCREEN), (1, BESIDE)]);
    fills(&mut fixture, BESIDE, "bar.1");

    fixture.show_on([(0, SCREEN)]);
    fills(&mut fixture, SCREEN, "bar.0");
    assert_eq!(fixture.display_of(2), Some(0));

    assert!(fixture.press(Modifiers::LOGO, Key::ArrowDown));
    let restored = fixture.window_rect(2).expect("the window shows");
    assert!(
        SCREEN.contains(restored.min) && restored.size() == was.size(),
        "restored, it has the size it had and its grip is on the display left: {restored:?}"
    );
}
