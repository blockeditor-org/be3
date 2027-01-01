use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent};

use super::*;

#[test]
fn the_table_is_the_first_of_the_tabs_of_its_views() {
    let [view, table] = [1, 2].map(Uuid::from_u128);
    let mut harness = BeuiTest::<DatabaseViewRoot>::editing(view);
    let root = BlockParent::Root;
    let store = harness.store();
    store.add_block(BlockInfo::new(table, DatabaseContent::CONTENT_TYPE, root));
    let mut board = BlockInfo::new(view, DatabaseViewContent::CONTENT_TYPE, root);
    board.references = vec![table];
    board.set_name("Board".to_owned());
    store.add_block(board);
    harness.hold(None, DatabaseViewContent::new(&DatabaseView::of(table)));
    harness.hold(Some(table), DatabaseContent::default());
    harness.settle();

    let [own, board] = [table, view].map(|id| format!("database-view.view.{id}"));
    assert_eq!(harness.label(&own), "All");
    assert_eq!(harness.label(&board), "Board");
    assert!(harness.rect_of(&own).right() <= harness.rect_of(&board).left());
}
