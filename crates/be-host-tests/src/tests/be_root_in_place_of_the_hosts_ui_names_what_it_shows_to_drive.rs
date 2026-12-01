use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_names_what_it_shows_to_drive() {
    // Drive reads the root's accessibility tree: those of the apps it embeds (the files' Account
    // and settings button), placed where they show, so a press by name lands where they are,
    // and its own surfaces' (the host menu panel it draws, its palette), named once they show.
    // Its own menu button does not show while the session's editor runs, which opens the menu
    // from a button of its own.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    let (x, y, width, height) = host.place("#file-tree.host-menu");
    assert!(
        x > 0.0 && y > 0.0 && width > 0.0 && height > 0.0,
        "the files' button is placed where it shows, at {x},{y} size {width}x{height}"
    );
    assert!(
        !host.shown("Button \"Menu\""),
        "the root's own menu button gives way to the files' button"
    );
    host.click("#file-tree.host-menu");
    host.run(&["settle"]);
    host.snapshot("be_root_draws_the_hosts_menu_panel");
    // A surface of the root's own opened since is named too, and gone once it closes.
    host.key("ctrl+shift+p");
    host.wait("#root.palette.search");
    host.key("Escape");
    host.gone("#root.palette");
    host.close();
}
