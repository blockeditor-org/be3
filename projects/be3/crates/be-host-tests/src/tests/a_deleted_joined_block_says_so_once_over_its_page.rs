use super::*;

const DELETED_BAR: &str = "GenericContainer #workspace.deleted at";

#[test]
fn a_deleted_joined_block_says_so_once_over_its_page() {
    let mut host = HostTest::start(Options::default());
    open_beui_demo(&mut host);
    let more = row_menu(&mut host, "beui demo");
    host.click(&more);
    host.click("MenuItem \"Delete\"");
    host.wait("#workspace.deleted.restore");
    host.run(&["settle"]);
    assert_eq!(
        host.count(DELETED_BAR),
        1,
        "the page says that the block was deleted, and the panel beside it does not"
    );
    assert!(
        !host.shown("#file-tree.reveal"),
        "nothing is offered of a row the files have no name for"
    );
    host.snapshot("a_deleted_joined_block_says_so_once_over_its_page");
    host.close();
}
