use super::*;

/// The page that back leads to stays open however long the one over it is read, so its app isn't
/// started anew: the files show as soon as a finger moves the text, both where they were left for it
/// and where the app started on the text, and so never showed them.
#[test]
fn on_a_phone_the_files_wait_beneath_a_text_however_long_it_is_read() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x844"]);
    open_add_to_my_files(&mut host);
    host.wait("#picker.more");
    host.pause(600);
    host.run(&["tap", "MenuItem \"Text\""]);
    host.pause(600);
    host.wait("Pane \"Text\"");
    show_at_once(&mut host, "left for the text");

    host.restart_on_a_phone("Pane \"Text\"");
    host.wait("#dock.back");
    show_at_once(&mut host, "never shown since the start");
    host.close();
}

fn files_editor(host: &mut HostTest) -> Option<String> {
    let running = host.run(&["running"]);
    let line = running.lines().find(|line| line.contains("be3.file-tree"));
    line.map(str::to_owned)
}

fn show_at_once(host: &mut HostTest, files: &str) {
    // Longer than an app that nothing needs is kept.
    host.pause(40_000);
    let waiting = files_editor(host);
    assert!(waiting.is_some(), "the files' editor is open: {files}");
    assert!(
        !host.shown("TreeItem \"Text\""),
        "covered, they are not drawn"
    );
    host.run(&["back", "left"]);
    host.run(&["back", "0.6"]);
    host.pause(16);
    assert!(host.shown("TreeItem \"Text\""), "the files, {files}");
    assert_eq!(files_editor(host), waiting, "the same one shows them");
    host.run(&["back", "cancel"]);
    host.pause(1000);
}
