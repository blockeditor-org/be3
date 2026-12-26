use super::*;

/// The desktop as the PineNote runs it: with no keyboard attached, a field focused as its view
/// opens (the Apps panel's search, the files' filter, More blocks' search, a text whose tab is
/// shown again) leaves the on-screen keyboard closed, and tapping one opens it, whose keys type
/// into it, in the E-paper theme.
#[test]
fn an_e_paper_tablet_types_on_the_keyboard_a_tapped_field_opens() {
    let mut host = HostTest::start(Options {
        desktop: true,
        epaper: true,
        ..Options::default()
    });
    host.run(&["tap", "#desktop.apps"]);
    host.run(&["settle"]);
    host.gone("#keyboard.close");
    host.run(&["tap", "#desktop.apps.sessions.new"]);
    host.wait("SearchInput \"Filter files\"");
    host.gone("#keyboard.close");
    host.run(&["tap", "SearchInput \"Filter files\""]);
    host.wait("#keyboard.close");
    for key in ["t", "e", "a"] {
        host.run(&["tap", &format!("Button \"{key}\"")]);
    }
    host.wait("SearchInput \"Filter files\" value=\"tea\" focused");
    host.snapshot("an_e_paper_tablet_types_on_the_on_screen_keyboard");

    host.run(&["tap", "Button \"Clear\""]);
    host.run(&["tap", "#keyboard.close"]);
    host.gone("#keyboard.close");

    host.run(&["tap", NEW]);
    host.run(&["tap", NEW_IN_MY_FILES]);
    host.wait("#picker.more");
    host.run(&["tap", "#picker.more"]);
    host.wait("SearchInput \"Search block types\" focused");
    host.run(&["settle"]);
    host.gone("#keyboard.close");
    host.run(&["tap", "SearchInput \"Search block types\""]);
    host.wait("#keyboard.close");
    for key in ["t", "e", "x", "t"] {
        host.run(&["tap", &format!("Button \"{key}\"")]);
    }
    host.run(&["settle"]);
    host.run(&["tap", "ListBoxOption \"Text\" selected #picker.item."]);
    host.gone("#picker.search");
    host.run(&["tap", "#keyboard.close"]);
    host.gone("#keyboard.close");

    let file = std::env::temp_dir().join(format!("be3-imported-{}.png", std::process::id()));
    std::fs::write(&file, PNG).expect("the test writes the image it imports");
    host.run(&["tap", NEW]);
    host.run(&["tap", NEW_IN_MY_FILES]);
    host.wait("#picker.more");
    host.run(&["upload", &file.to_string_lossy(), "\"Import a file…\""]);
    host.wait("TreeItem \"be3-imported");
    host.run(&["settle"]);
    host.gone("#keyboard.close");
    for tab in ["Text", "be3-imported", "Text", "Settings", "Files"] {
        host.run(&["tap", &format!("Tab \"{tab}")]);
        host.run(&["settle"]);
        host.gone("#keyboard.close");
    }
    host.wait("MultilineTextInput");
    host.close();
    let _ = std::fs::remove_file(&file);
}
