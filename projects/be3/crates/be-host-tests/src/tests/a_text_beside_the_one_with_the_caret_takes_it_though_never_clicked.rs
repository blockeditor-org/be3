use super::*;

/// Two texts side by side share one document of their app: the one whose tab is pressed takes the
/// caret from the other, which still has it as the keyboard goes, though it was never clicked.
#[test]
fn a_text_beside_the_one_with_the_caret_takes_it_though_never_clicked() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
        host.double_click(&format!("TreeItem \"{name}\""));
        host.wait("MultilineTextInput focused");
        host.type_text(name);
        host.run(&["click", &format!("Tab \"{name}\""), "right"]);
        host.click("MenuItem \"Close tab\"");
        host.gone(&format!("Tab \"{name}\""));
    }
    for name in ["One", "Two"] {
        host.click(&format!("TreeItem \"{name}\""));
        host.wait(&format!("Tab \"{name}\" selected"));
    }
    host.run(&["down", "Tab \"Two\""]);
    host.run(&["move", "700,300"]);
    host.run(&["move", "1085,400"]);
    host.pause(300);
    host.run(&["up"]);
    host.wait("MultilineTextInput value=\"One\"");
    host.wait("MultilineTextInput value=\"Two\"");
    host.click("Tab \"One\"");
    host.wait("MultilineTextInput value=\"One\" focused");
    host.type_text("1");
    host.wait("MultilineTextInput value=\"One1\" focused");
    host.click("Tab \"Two\"");
    host.wait("MultilineTextInput value=\"Two\" focused");
    host.type_text("2");
    host.wait("MultilineTextInput value=\"Two2\" focused");
    host.close();
}
