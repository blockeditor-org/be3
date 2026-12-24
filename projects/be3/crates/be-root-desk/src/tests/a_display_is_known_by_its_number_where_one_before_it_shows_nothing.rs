use super::*;

#[test]
fn a_display_is_known_by_its_number_where_one_before_it_shows_nothing() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[2]);
    fixture.show_on([(0, SCREEN), (2, BESIDE)]);
    let bar = fixture.test.rect_of("bar.2");
    assert!(
        BESIDE.contains_rect(bar),
        "the third display's bar is on it while the second is closed: {bar:?}"
    );

    assert!(fixture.press(shifted(Modifiers::LOGO), Key::ArrowRight));
    assert_eq!(fixture.display_of(2), Some(2));
    assert!(fixture.press(Modifiers::LOGO, Key::ArrowUp));
    let filled = fixture.window_rect(2).expect("the window shows");
    assert!(
        BESIDE.contains_rect(filled) && filled.bottom() <= bar.top(),
        "a window maximized there keeps clear of that bar: {filled:?} {bar:?}"
    );
}
