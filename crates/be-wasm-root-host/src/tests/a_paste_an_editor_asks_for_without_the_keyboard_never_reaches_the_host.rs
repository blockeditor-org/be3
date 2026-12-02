use be_lib_geometry::pos2;
use be_sdk_api::shell_types::ShellMessage;
use be_sdk_root_testing::{ORIGIN, SCREEN_SIZE};

use super::*;

/// Whether what the root told its host of its editors' shells since it was last asked holds a
/// paste.
fn told_a_paste(root: &mut Root) -> bool {
    root.take_shell_tells().into_iter().any(|(_, _, messages)| {
        be_wasm_ops::decode::<Vec<ShellMessage>>(&messages)
            .is_some_and(|messages| {
                messages
                    .iter()
                    .any(|message| matches!(message, ShellMessage::Paste))
            })
    })
}

#[test]
fn a_paste_an_editor_asks_for_without_the_keyboard_never_reaches_the_host() {
    // The triangle asks to paste once its view loses the keyboard: the root, which reads the
    // clipboard only for the editor that has it, refuses, so its host never reads the clipboard
    // for it, or hands what it holds to the view that has the keyboard instead.
    let mut root = embedding();
    let mut time = 1;
    until(&mut root, &mut time, Vec::new(), "the triangle shows", |done| {
        shown(done).len() >= 3
    });
    // A press gives the triangle's screen the keyboard.
    let on_triangle = pos2(ORIGIN.0 + 10.0, ORIGIN.1 + SCREEN_SIZE.1 as f32 / 2.0);
    root.input(None, be_lib_ui_types::input::encode(&click(on_triangle)))
        .expect("the root takes input");
    for _ in 0..4 {
        time += 1;
        step(&mut root, time);
    }
    assert!(!told_a_paste(&mut root), "nothing asked to paste yet");

    // F2 opens the root's dialog, whose field takes the keyboard from the triangle.
    open_dialog(&mut root, &mut time);
    for _ in 0..8 {
        time += 1;
        step(&mut root, time);
    }
    assert!(
        !told_a_paste(&mut root),
        "the paste the triangle asked for without the keyboard was refused"
    );
}
