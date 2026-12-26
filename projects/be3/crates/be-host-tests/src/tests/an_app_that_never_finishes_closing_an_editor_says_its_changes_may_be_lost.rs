use super::*;

#[test]
fn an_app_that_never_finishes_closing_an_editor_says_its_changes_may_be_lost() {
    // An app that has yet to answer the close of its editor after half a minute is given up on,
    // which may lose the editor's last changes: a toast says so, though the app has another
    // editor open. Nothing waits for it any more: closing the window asks nothing.
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.wait("Tab \"Two\" selected");
    host.run(&["hold", "be3.text"]);
    host.click("#dock.tab.3.close");
    host.pause(32_000);
    host.wait("Text did not finish closing: Its last changes may be lost.");
    host.run(&["hold", "off"]);
    host.close();
}
