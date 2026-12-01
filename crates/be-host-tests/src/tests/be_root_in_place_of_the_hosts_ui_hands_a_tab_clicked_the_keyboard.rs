use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_hands_a_tab_clicked_the_keyboard() {
    // Two texts, each in a tab of the workspace's: a click on the tab of the one not shown asks
    // the keyboard into the text's tab, whose body the workspace's dock places in a settle the
    // docks do not show it in yet, so the ask waits for it, and the keyboard goes to the text.
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.wait("Tab \"Two\" selected");
    host.click("#file-tree.filter");
    host.click("Tab \"One\"");
    host.run(&["settle"]);
    host.wait("MultilineTextInput focused");
    host.close();
}
