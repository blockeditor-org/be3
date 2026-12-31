use super::*;

/// The desktop as the PineNote runs it: with no keyboard attached, a field focused as its view
/// opens (the Apps panel's search, the files' filter, the picker's search, a text whose tab is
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
    host.wait("#file-tree.search");
    host.gone("#keyboard.close");
    host.run(&["tap", "#file-tree.search"]);
    host.wait("#picker.page");
    host.run(&["tap", "#picker.search"]);
    host.wait("#keyboard.close");
    for key in ["t", "e", "a"] {
        host.run(&["tap", &format!("Button \"{key}\"")]);
    }
    host.wait("value=\"tea\" focused");
    host.snapshot("an_e_paper_tablet_types_on_the_on_screen_keyboard");

    host.run(&["tap", "#keyboard.close"]);
    host.key("Escape");
    host.gone("#picker.page");
    host.gone("#keyboard.close");

    let new = files_button(&mut host, "new");
    host.run(&["tap", &new]);
    host.wait("#picker.page");
    host.run(&["settle"]);
    host.gone("#keyboard.close");
    host.run(&["tap", "TextInput \"Name\""]);
    host.wait("#keyboard.close");
    for key in ["t", "e", "x", "t"] {
        host.run(&["tap", &format!("Button \"{key}\"")]);
    }
    host.run(&["settle"]);
    let text = kind_of_block(&mut host, "Text");
    host.run(&["tap", &text]);
    host.gone("#picker.page");
    host.gone("#keyboard.close");

    let file = std::env::temp_dir().join(format!("be3-imported-{}.png", std::process::id()));
    std::fs::write(&file, PNG).expect("the test writes the image it imports");
    let new = files_button(&mut host, "new");
    host.run(&["tap", &new]);
    host.wait("#picker.page");
    host.run(&["upload", &file.to_string_lossy(), "#picker.new.import"]);
    host.wait("TreeItem \"be3-imported");
    host.run(&["settle"]);
    host.gone("#keyboard.close");
    // Named what was typed.
    for tab in ["text", "be3-imported", "text"] {
        host.run(&["tap", &format!("Tab \"{tab}")]);
        host.run(&["settle"]);
        host.gone("#keyboard.close");
    }
    host.wait("MultilineTextInput");
    host.close();
    let _ = std::fs::remove_file(&file);
}
