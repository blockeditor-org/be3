use super::*;

fn f12(pressed: bool, repeat: bool) -> Input {
    Input::Key(be_lib_ui_types::Keystroke {
        key: Some(Key::F12),
        pressed,
        repeat,
        evdev: None,
        text: None,
    })
}

#[test]
fn a_key_that_marks_is_nobodys_until_it_is_let_go() {
    let mut routes = Routes::default();
    assert_eq!(
        routes.marks(&f12(true, false)),
        None,
        "F12 alone is the root's"
    );
    assert_eq!(routes.marks(&f12(false, false)), None);
    routes.modifiers.ctrl = true;
    routes.modifiers.shift = true;
    assert_eq!(routes.marks(&f12(true, false)), Some(true));
    assert_eq!(routes.marks(&f12(true, true)), Some(false));
    // Ctrl and Shift let go of first.
    routes.modifiers = Default::default();
    assert_eq!(routes.marks(&f12(false, false)), Some(false));
    assert_eq!(routes.marks(&f12(false, false)), None);
}
