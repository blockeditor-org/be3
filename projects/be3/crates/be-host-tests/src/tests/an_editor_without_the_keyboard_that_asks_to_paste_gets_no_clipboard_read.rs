use super::*;

/// The triangle asks to paste on P, and again as it loses the keyboard: the root reads the
/// clipboard for the first and not for the second, since an editor without the keyboard is
/// brought no paste.
#[test]
fn an_editor_without_the_keyboard_that_asks_to_paste_gets_no_clipboard_read() {
    let mut host = HostTest::start(Options::default());
    open_triangle(&mut host, "Triangle");
    host.run(&["clipboard", "copied"]);
    assert_eq!(asked_of_host(&host, "paste"), 0, "nothing pasted yet");
    host.key("p");
    host.run(&["settle"]);
    let read = asked_of_host(&host, "paste");
    assert!(
        read > 0,
        "the clipboard is read for the editor that has the keyboard"
    );
    host.click("SearchInput \"Filter files\"");
    host.run(&["settle"]);
    assert_eq!(
        asked_of_host(&host, "paste"),
        read,
        "and not for one that asks once it lost it"
    );
    host.close();
}
