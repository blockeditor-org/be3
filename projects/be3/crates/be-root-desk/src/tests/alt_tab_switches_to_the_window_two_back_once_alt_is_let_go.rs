use super::*;

#[test]
fn alt_tab_switches_to_the_window_two_back_once_alt_is_let_go() {
    let mut fixture = Fixture::with_windows(&[1, 2, 3]);
    assert!(fixture.hold(Modifiers::ALT, Key::Tab));
    assert!(fixture.hold(Modifiers::ALT, Key::Tab));
    let listed = |fixture: &Fixture| {
        let ids = fixture.test.test_ids();
        ids.iter().any(|(id, _)| id.starts_with("dock.switch."))
    };
    assert!(
        listed(&fixture),
        "the switcher lists the windows while Alt is held"
    );
    fixture
        .test
        .snapshot("alt_tab_switches_to_the_window_two_back_once_alt_is_let_go");
    assert_eq!(
        fixture.layout.focused(),
        Some(3),
        "stepping past a window focuses nothing"
    );
    fixture.let_go();
    assert_eq!(
        fixture.layout.focused(),
        Some(1),
        "letting go of Alt gives the window two back the keyboard"
    );
    assert!(!listed(&fixture));

    assert!(fixture.press(Modifiers::ALT, Key::Tab));
    assert_eq!(
        fixture.layout.focused(),
        Some(3),
        "the window passed over stays behind the one in front before the switch"
    );

    let escape = KeyChord::new(Key::Escape, Modifiers::ALT);
    assert!(
        !fixture.intercepted().contains(&escape),
        "a program keeps Alt+Escape while nothing is being switched"
    );
    assert!(fixture.hold(Modifiers::ALT, Key::Tab));
    assert!(fixture.press(Modifiers::ALT, Key::Escape));
    assert!(!listed(&fixture));
    assert_eq!(
        fixture.layout.focused(),
        Some(3),
        "Escape leaves the switcher without switching"
    );
}
