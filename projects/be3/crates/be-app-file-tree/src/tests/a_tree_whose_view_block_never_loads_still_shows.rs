use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent};
use be_sdk_test::BeuiTest;

use super::*;

/// A page viewed through a block it cannot see (deleted elsewhere, or no longer shared), whose
/// content therefore never loads, shows its rows all the same, and opens them.
#[test]
fn a_tree_whose_view_block_never_loads_still_shows() {
    let gone = Uuid::new_v4();
    let host = Host::default();
    host.set_view_block(Some(gone));
    let mut test = BeuiTest::<FileTreeRoot>::new(open(&host, MY_FILES));
    let mine = BlockInfo::new(
        Uuid::new_v4(),
        Uuid::from_u128(0x6e6f_7465),
        BlockParent::Block(MY_FILES),
    );
    let workspace = files_workspace(&host, std::slice::from_ref(&mine));
    test.store().add_block(workspace);
    test.store().add_block(mine.clone());
    for _ in 0..20 {
        test.step(Vec::new());
    }
    assert!(
        test.shown(&format!("file-tree.{}.row", mine.id)),
        "the files show though the view block never loads"
    );
    test.click(format!("file-tree.{}.row", mine.id));
    test.run();
    let opened = test.take_opens().into_iter().map(|open| open.block_id);
    assert_eq!(opened.collect::<Vec<_>>(), [mine.id]);
}
