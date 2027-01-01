use super::*;

/// The menu a right press on a tab opens is the root's dock's own, which takes the keyboard while it
/// is open: a row of the files, or the text typed in, has it again once the menu is escaped. A row that
/// puts two pages together, or closes one, goes on in the one shown then.
#[test]
fn a_tabs_menu_gives_the_keyboard_back_to_what_had_it_as_it_closes() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.wait("Tab \"Two\" selected");
    host.click("TreeItem \"Two\"");
    host.wait("TreeItem \"Two\" description=\"Text\" selected focused");
    host.run(&["click", "Tab \"One\"", "right"]);
    host.wait("MenuItem \"Close tab\"");
    host.key("Escape");
    host.gone("MenuItem \"Close tab\"");
    host.wait("TreeItem \"Two\" description=\"Text\" selected focused");

    host.click("#text.surface");
    host.type_text("more");
    host.run(&["click", "Tab \"One\"", "right"]);
    host.wait("MenuItem \"Close tab\"");
    host.key("Escape");
    host.gone("MenuItem \"Close tab\"");
    host.type_text("!");
    host.wait("MultilineTextInput value=\"more!\" focused");

    host.click("TreeItem \"Two\"");
    host.run(&["click", "Tab \"One\"", "right"]);
    host.click("MenuItem \"Add next tab to this tab\"");
    host.wait("Tab \"Two +1\" selected");
    host.type_text("?");
    host.wait("MultilineTextInput value=\"more!?\" focused");

    // Without its other document the tab shows the one left, which goes on in its place.
    host.run(&["click", "Tab \"Two\"", "right"]);
    host.wait("MenuItem \"Close document\"");
    host.click("#dock.tab.close");
    host.gone("Tab \"Two\"");
    host.type_text("one");
    host.wait("MultilineTextInput value=\"one\" focused");
    host.close();
}
