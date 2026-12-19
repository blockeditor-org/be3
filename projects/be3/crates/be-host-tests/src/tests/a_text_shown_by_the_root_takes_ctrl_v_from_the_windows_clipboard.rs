use super::*;

#[test]
fn a_text_shown_by_the_root_takes_ctrl_v_from_the_windows_clipboard() {
    // The root shows the text's editor, which has the keyboard once clicked: the root reads the
    // window's clipboard for the text's screen the key reaches, as the formats it takes, through
    // its own `host.paste`, and hands it to that screen while it still has the keyboard.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["clipboard", "words from the clipboard"]);
    host.key("ctrl+v");
    host.wait("words from the clipboard");
    host.close();
}
