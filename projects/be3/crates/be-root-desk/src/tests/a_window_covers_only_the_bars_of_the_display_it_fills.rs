use super::*;

#[test]
fn a_window_covers_only_the_bars_of_the_display_it_fills() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[2]);
    let bar = fixture.test.rect_of("bar.0");
    let was = fixture.window_rect(2).expect("the window shows");
    let grip = pos2(was.center().x, was.top() - 16.0);
    fixture.test.down(grip, PointerButton::Primary);
    fixture.test.hover(pos2(bar.center().x, bar.top() - 60.0));
    fixture.wait(300);
    fixture.test.snapshot("a_window_dragged_beneath_the_bars");
    fixture.test.up(grip, PointerButton::Primary);
    fixture.test.settle();

    fixture.screen_input(ScreenInputState {
        walls: Vec::new(),
        regions: Vec::new(),
        touch_downs: 0,
    });
    assert!(fixture.press(Modifiers::LOGO, Key::F));
    assert!(
        !fixture.test.shown("bar.0") && fixture.test.shown("bar.1"),
        "full screen on the first display, it covers that display's bars alone"
    );
    let filled = fixture.window_rect(2).expect("the window shows");
    assert_eq!(filled, SCREEN);
    assert!(fixture.press(Modifiers::LOGO, Key::F));

    assert!(fixture.press(shifted(Modifiers::LOGO), Key::ArrowRight));
    assert!(fixture.press(Modifiers::LOGO, Key::F));
    assert!(
        fixture.test.shown("bar.0") && !fixture.test.shown("bar.1"),
        "and the other way round once it is on the second"
    );
    let filled = fixture.window_rect(2).expect("the window shows");
    assert_eq!(filled, BESIDE);
}
