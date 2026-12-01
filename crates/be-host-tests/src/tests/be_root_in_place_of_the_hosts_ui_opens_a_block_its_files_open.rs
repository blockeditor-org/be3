use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_opens_a_block_its_files_open() {
    // A canvas made and its tab closed: a press on the canvas in the Files asks the host to open
    // it, which hands it to the workspace, and the workspace opens it in a tab.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("Button \"Close tab\"");
    host.wait("No file open");
    host.run(&["settle"]);
    host.click("TreeItem \"Canvas\"");
    host.run(&["settle"]);
    host.snapshot("be_root_opens_a_block_its_files_open");
    host.close();
}
