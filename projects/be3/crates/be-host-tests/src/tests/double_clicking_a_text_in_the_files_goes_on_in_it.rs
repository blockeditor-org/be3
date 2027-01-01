use super::*;

/// One click on a file, or an arrow key, shows it and leaves the keyboard in the files. A double
/// click or Enter goes on in it, whether its tab is already there or it is opened anew.
#[test]
fn double_clicking_a_text_in_the_files_goes_on_in_it() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.click("#file-tree.files > TreeItem \"One\"");
    host.wait("Tab \"One\" selected");
    host.run(&["settle"]);
    host.wait("TreeItem \"One\" description=\"Text\" selected focused");
    host.key("ArrowDown");
    host.wait("TreeItem \"Two\" description=\"Text\" focused");

    host.double_click("#file-tree.files > TreeItem \"Two\"");
    host.wait("Tab \"Two\" selected");
    host.wait("MultilineTextInput focused");
    host.type_text("two");
    host.wait("MultilineTextInput value=\"two\" focused");

    host.click("#file-tree.files > TreeItem \"One\"");
    host.key("Enter");
    host.wait("Tab \"One\" selected");
    host.wait("MultilineTextInput focused");
    host.type_text("one");
    host.wait("MultilineTextInput value=\"one\" focused");

    for name in ["One", "Two"] {
        host.run(&["click", &format!("Tab \"{name}\""), "right"]);
        host.click("#dock.tab.close");
        host.gone(&format!("Tab \"{name}\""));
    }
    host.double_click("#file-tree.files > TreeItem \"One\"");
    host.wait("Tab \"One\" selected");
    host.wait("MultilineTextInput value=\"one\" focused");
    host.type_text("!");
    host.wait("MultilineTextInput value=\"one!\" focused");
    host.close();
}
