use super::*;

#[test]
fn a_super_chord_does_not_open_the_apps_panel() {
    let mut fixture = Fixture::with_windows(&[1]);
    fixture.test.key_down(Key::Logo);
    fixture.test.key(Key::ArrowLeft, Modifiers::LOGO);
    fixture.test.key_up(Key::Logo);
    fixture.settle();
    assert!(
        !fixture.test.shown("desktop.apps.panel"),
        "Super let go after a chord is no tap, so the Apps panel stays shut"
    );
}
