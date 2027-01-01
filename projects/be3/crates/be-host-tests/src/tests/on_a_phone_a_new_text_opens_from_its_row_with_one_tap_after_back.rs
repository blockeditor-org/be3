use super::*;

/// On a phone a new block opens in the files' place, so its row in the files is not left waiting
/// for a name: back from it, one tap on its row opens it again.
#[test]
fn on_a_phone_a_new_text_opens_from_its_row_with_one_tap_after_back() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    // On a phone the picker is a sheet, which slides up on the clock: a tap aimed at a row while
    // it slides lands where the row was (projects/be3/guides/running/drive.md, Targets). It slides away after.
    host.wait("#picker.page");
    host.pause(600);
    let kind = kind_of_block(&mut host, "Text");
    host.run(&["tap", &kind]);
    host.pause(600);
    host.wait("Pane \"Text\"");
    host.wait("MultilineTextInput focused");
    host.run(&["back"]);
    host.pause(600);
    host.gone("Pane \"Text\"");
    goes_into(&mut host, "My files");
    host.wait("TreeItem \"Text\"");
    assert!(
        !host.shown("TextInput \"Name\""),
        "no name field waits in the files"
    );
    host.run(&["tap", "TreeItem \"Text\""]);
    host.wait("Pane \"Text\"");
    host.close();
}
