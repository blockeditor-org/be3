use super::*;

/// What the clipboard holds comes only in a frame, and none is drawn as the app is left.
#[test]
fn a_text_typed_just_before_a_phone_ends_the_app_is_kept_though_a_paste_has_yet_to_land() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["clipboard", "Late"]);
    host.run(&["pastes", "hold"]);
    host.run(&["--no-settle", "key", "ctrl+v"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.type_leave_and_end("Kept");
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
