use super::*;

#[test]
fn an_app_that_never_finishes_closing_an_editor_says_its_changes_may_be_lost() {
    // An app that has yet to answer the close of its editor after half a minute is stopped, which
    // may lose the editor's last changes: a toast says so, and closing the window meanwhile asks
    // before discarding them.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.run(&["hold", "be3.text"]);
    host.click("Button \"Close tab\"");
    host.wait("No file open");
    host.run(&["--no-settle", "close"]);
    host.pause(32_000);
    host.wait("Text stopped, so its last changes may be lost: It did not finish closing");
    host.wait(DISCARD);
    host.click("Button \"Cancel\"");
    host.run(&["hold", "off"]);
    host.close();
}
