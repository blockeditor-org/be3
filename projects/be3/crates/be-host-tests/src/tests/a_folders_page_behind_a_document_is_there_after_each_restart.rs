use super::*;

#[test]
fn a_folders_page_behind_a_document_is_there_after_each_restart() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    makes_a_folder(&mut host, "Outer");
    goes_into(&mut host, "Outer");
    files_does(&mut host, "new");
    choose_type(&mut host, "Text");
    host.key("Enter");
    host.wait("#text.surface");
    for _ in 0..2 {
        host.synced();
        host.run(&["settle"]);
        host.restart();
        host.wait("#text.surface");
        host.click("Button \"Close tab\"");
        lists_what_is_in(&mut host, "Outer");
        host.synced();
        host.run(&["settle"]);
        host.restart();
        lists_what_is_in(&mut host, "Outer");
        host.click("#file-tree.page > TreeItem \"Text\"");
        host.wait("#text.surface");
    }
    host.close();
}
