use super::*;

/// Ctrl+Tab between texts whose own views have the keyboard: let go of each time it goes back and
/// forth between two, and held it goes on through the tabs, until it is let go of.
#[test]
fn ctrl_tab_walks_the_workspace_tabs_while_an_editor_has_the_keyboard() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.wait("Tab \"Two\" selected");
    host.click("#text.surface");
    host.type_text("typed");
    host.wait("typed");
    // The text editor's view has the keyboard: the workspace takes Ctrl+Tab ahead of it.
    host.key("ctrl+tab");
    host.wait("Tab \"One\" selected");
    host.key("ctrl+shift+tab");
    host.wait("Tab \"My files\" selected");
    host.click("Tab \"Two\"");
    host.click("#text.surface");

    start_adding_to_my_files(&mut host, "Text");
    host.key("ctrl+a");
    host.type_text("Three");
    host.key("Enter");
    host.wait("Tab \"Three\" selected");
    for (tab, text) in [
        ("Three", "third"),
        ("Two", "second"),
        ("One", "first"),
        ("Three", "last"),
    ] {
        host.click(&format!("Tab \"{tab}\""));
        host.click("#text.surface");
        host.type_text(text);
        host.wait(text);
    }
    host.run(&["keydown", "ctrl"]);
    for shown in ["One", "Two", "My files", "Three", "One"] {
        host.key("tab");
        host.wait(&format!("Tab \"{shown}\" selected"));
    }
    host.run(&["keyup", "ctrl"]);
    host.key("ctrl+tab");
    host.wait("Tab \"Three\" selected");
    host.close();
}
