use super::*;

#[test]
fn a_text_shown_by_the_root_takes_ctrl_v_from_the_windows_clipboard() {
    // The root shows the text's editor, which has the keyboard once clicked: Ctrl+V reads the
    // window's clipboard as the formats the text takes (`frame-done.pastes`) and hands it over
    // as input, which the root routes to the text.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["clipboard", "words from the clipboard"]);
    host.key("ctrl+v");
    host.wait("words from the clipboard");
    host.close();
}
