use super::*;

#[test]
fn escape_closes_the_apps_panel_and_gives_the_focus_back_to_its_button() {
    let mut fixture = Fixture::new();
    fixture.settle();
    fixture.walk_to("desktop.apps");
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert!(fixture.test.shown("desktop.apps.panel"));
    assert!(
        fixture.test.wants_keyboard(),
        "the panel's search takes the focus and asks for the keyboard"
    );

    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    assert!(!fixture.test.shown("desktop.apps.panel"));
    assert!(
        fixture.focused_on("desktop.apps"),
        "closing it gives the focus back to the button that opened it"
    );
    assert!(!fixture.test.wants_keyboard());
}
