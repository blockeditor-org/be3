use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent};

use super::*;

#[test]
fn an_arrow_on_a_views_tab_opens_none_and_enter_does() {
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
    harness.click(&board);
    assert!(harness.take_opens().is_empty(), "it is the one shown");
    harness.key(Key::ArrowLeft, Modifiers::NONE);
    assert!(harness.take_opens().is_empty());
    harness.key(Key::Enter, Modifiers::NONE);
    let opened = harness.take_opens();
    assert_eq!(opened.len(), 1, "the table is opened: {opened:?}");

    harness.key(Key::ArrowRight, Modifiers::NONE);
    harness.click(&own);
    assert_eq!(harness.take_opens().len(), 1, "as a press opens it");
}
