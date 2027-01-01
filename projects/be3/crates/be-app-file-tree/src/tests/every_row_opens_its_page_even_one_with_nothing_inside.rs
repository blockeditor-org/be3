use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::{BlockQuery, PagePlace};

use super::*;

/// Any block can be a page of the files, whatever its press does: a canvas too, which its row opens
/// as a document.
#[test]
fn every_row_opens_its_page_even_one_with_nothing_inside() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let board = named_block(2, PLAIN, MY_FILES, "Board");
    let folder = folder_of(&mut fixture, 4, "Archive", Vec::new());
    my_files(&mut fixture, vec![board.clone(), folder.clone()]);
    fixture.settle();
    let document = [
        ("Show contents", PagePlace::Over),
        ("Show contents in new tab", PagePlace::Tab),
    ];
    let container = [
        ("Open", PagePlace::Over),
        ("Open in new tab", PagePlace::Tab),
    ];
    let blocks = [
        (board.id, document),
        (folder.id, container),
        (MY_FILES, container),
    ];
    for (block, (label, place)) in blocks
        .into_iter()
        .flat_map(|(block, places)| places.map(|place| (block, place)))
    {
        match place {
            PagePlace::Tab => fixture.choose(block, label),
            _ => fixture.choose_more(block, label),
        }
        let opens = fixture.test.take_opens();
        let opens: Vec<_> = opens
            .iter()
            .map(|open| (open.block_id, open.editor, open.page))
            .collect();
        assert_eq!(opens, [(block, Some(FILES_EDITOR), Some(place))]);
    }

    let mut fixture = page(board.clone(), Vec::new());
    assert!(
        fixture.says("Nothing here yet"),
        "the page of a block that holds nothing says so"
    );
    assert!(
        !fixture.test.menu_entry("file-tree.new").enabled,
        "New does nothing in a block that cannot hold others"
    );
    fixture
        .test
        .snapshot("the_page_of_a_block_with_nothing_in_it");

    let sketch = named_block(11, PLAIN, board.id, "Sketch");
    fixture
        .host
        .set_blocks(BlockQuery::References(board.id), vec![sketch.clone()]);
    fixture.settle();
    assert!(
        fixture.test.shown(&format!("file-tree.{}.row", sketch.id)),
        "what is added to the block is listed at once"
    );
}
