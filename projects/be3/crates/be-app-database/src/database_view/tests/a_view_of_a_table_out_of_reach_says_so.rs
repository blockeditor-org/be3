use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{AccessLevel, BlockInfo, BlockParent};

use super::*;

#[test]
fn a_view_of_a_table_out_of_reach_says_so() {
    let [view, table] = [1, 2].map(Uuid::from_u128);
    let mut harness = BeuiTest::<DatabaseViewRoot>::editing(view);
    let mut info = BlockInfo::new(table, DatabaseContent::CONTENT_TYPE, BlockParent::Root);
    info.access = AccessLevel::None;
    harness.store().add_block(info);
    harness.hold(None, DatabaseViewContent::new(&DatabaseView::of(table)));
    harness.run();
    assert!(harness.shown("database-view.no-access"));
    assert!(!harness.shown("database-view.new"));
    harness.snapshot("a_view_of_a_table_out_of_reach_says_so");
}
