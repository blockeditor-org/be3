use be_sdk_root_testing::{ORIGIN, SCREEN_SIZE};

use super::*;

/// The root built on be-sdk-root that embeds the triangle (crates/be-sdk-root-testing), staged as
/// an app.
const ROOT: &str = "be3.root-testing";

#[test]
fn a_root_in_place_of_the_hosts_ui_refuses_a_paste_asked_by_an_editor_without_the_keyboard() {
    let mut host = HostTest::root(ROOT);
    host.run(&["settle"]);
    // A press gives the triangle's screen the keyboard.
    let (left, top) = ORIGIN;
    let inside = format!("#root+{},{}", left + 10.0, top + SCREEN_SIZE.1 as f32 / 2.0);
    host.run(&["click", &inside]);
    host.run(&["settle"]);

    // F2 opens the root's dialog, whose field takes the keyboard: the triangle, which then asks
    // to paste, no longer has it, so the root refuses, and what the clipboard holds reaches no
    // view, the field included.
    host.run(&["clipboard", "secret"]);
    host.key("F2");
    host.run(&["settle"]);
    host.type_text("ok");
    host.run(&["settle"]);
    host.key("ctrl+a");
    host.key("ctrl+c");
    host.run(&["settle"]);
    assert_eq!(
        host.run(&["clipboard"]).trim(),
        "ok",
        "the field holds only what was typed: the paste the triangle asked for without the \
         keyboard was refused"
    );
    host.close();
}
