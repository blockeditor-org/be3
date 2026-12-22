use be_sdk_beui::{PickableWindowsWatch, PicksWindowsWatch};

use be_sdk_beui::beui::accesskit::Role;

use super::*;

/// What a screen reader reads of the control with the focus.
fn announced(fixture: &Fixture) -> (Role, String) {
    let document = fixture.test.document();
    let tree = document
        .accessibility_view()
        .expect("the desktop has an accessibility tree");
    let node = tree
        .focus()
        .and_then(|focus| tree.get(&focus))
        .expect("a control has the focus");
    (node.role(), node.label().unwrap_or_default().to_owned())
}

#[test]
fn the_pickers_rows_are_walked_by_keyboard_and_say_what_they_show() {
    let mut fixture = Fixture::new();
    fixture.test.set_watched::<PicksWindowsWatch>(&true);
    fixture.settle();
    fixture.test.click("desktop.pick");
    fixture.settle();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.test.set_watched::<PickableWindowsWatch>(&vec![
        pickable(1, WindowKind::Display, "DELL U2720Q"),
        pickable(2, WindowKind::Window, "Notes"),
        pickable(3, WindowKind::Window, ""),
    ]);
    fixture.settle();
    for (chord, title) in [
        (Modifiers::NONE, "DELL U2720Q"),
        (Modifiers::NONE, "Notes"),
        (Modifiers::NONE, "Untitled window"),
        (Modifiers::SHIFT, "Notes"),
    ] {
        fixture.test.key(Key::Tab, chord);
        fixture.settle();
        assert_eq!(announced(&fixture), (Role::Button, title.to_owned()));
    }

    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_host_calls(be_sdk_test::requested::pick_window),
        [(2, None)],
        "Enter picks the row with the focus"
    );
    assert!(!fixture.test.watches::<PickableWindowsWatch>());
    assert_eq!(
        announced(&fixture),
        (Role::Button, "Show a window or display".to_owned()),
        "and the focus goes back to the button that opened the picker"
    );
}
