use super::*;

/// Its button, gone to by Tab, keeps the keyboard, not the page that had it before.
#[test]
fn a_docks_menu_opened_by_the_keyboard_gives_it_back_as_it_closes() {
    const BUTTON: &str = "Button \"More\" focused";
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Performance");
    host.wait("Tab \"Performance\" selected");
    host.run(&["settle"]);
    let mut left = 20;
    while !host.shown(BUTTON) {
        assert!(left > 0, "Tab never came to it: {}", host.tree());
        left -= 1;
        host.key("Tab");
        host.run(&["settle"]);
    }
    host.key("Enter");
    host.wait("Menu");
    host.key("Escape");
    host.gone("Menu");
    host.run(&["settle"]);
    assert!(host.shown(BUTTON), "{}", host.tree());
    host.close();
}
