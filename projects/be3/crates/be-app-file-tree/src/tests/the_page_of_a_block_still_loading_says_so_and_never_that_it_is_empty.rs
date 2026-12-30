use std::time::Duration;

use be_sdk_beui::BlockQuery;

use super::*;

#[test]
fn the_page_of_a_block_still_loading_says_so_and_never_that_it_is_empty() {
    let host = Host::default();
    host.set_view_block(Some(PAGE_VIEW));
    let listed = named_block(2, PLAIN, MY_FILES, "Board");
    let board = listed.id;
    let files = editor();
    let store = files.test.store();
    store.add_block(listed);
    store.leave_listing(BlockQuery::References(board));
    let test = BeuiTest::new_beside(&files.test, open(&host, board));
    let mut fixture = Fixture { test, host };
    let view = EditorViewContent::default();
    fixture.test.hold(Some(PAGE_VIEW), view);
    fixture.settle();
    fixture.test.advance(Duration::from_millis(300));
    fixture.test.run();
    assert!(
        !fixture.test.shown("file-tree.filter") && !fixture.says("Nothing here yet"),
        "the page is loading, and never says that it holds nothing"
    );
    fixture.test.snapshot("the_page_of_a_block_still_loading");

    fixture
        .host
        .fail_blocks(BlockQuery::References(board), "Offline".to_owned());
    fixture.settle();
    assert!(
        fixture.says("Offline") && !fixture.says("Nothing here yet"),
        "a block that could not be listed says why rather than that it holds nothing"
    );

    fixture
        .host
        .set_blocks(BlockQuery::References(board), Vec::new());
    fixture.settle();
    assert!(
        fixture.says("Nothing here yet") && !fixture.says("Loading…"),
        "once the host lists the block as holding nothing, the files say so"
    );
}
