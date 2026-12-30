use be_sdk_beui::be_block_content::EditorView;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_sdk_test::BeuiTest;

use super::*;

/// A tree viewed through a block it cannot see (deleted elsewhere, or no longer shared), whose
/// content therefore never loads, shows its files all the same, and opens them.
#[test]
fn a_tree_whose_view_block_never_loads_still_shows() {
    let (tree, gone) = (Uuid::new_v4(), Uuid::new_v4());
    let host = Host::default();
    host.set_view_block(Some(gone));
    let mut test = BeuiTest::<FileTreeRoot>::new(open(&host, tree));
    let mut mine = BlockInfo::new(
        Uuid::new_v4(),
        Uuid::from_u128(0x6e6f_7465),
        BlockParent::Block(MY_FILES),
    );
    mine.references = vec![Uuid::new_v4()];
    test.store()
        .add_block(files_workspace(&host, std::slice::from_ref(&mine)));
    test.store().add_block(mine.clone());
    test.hold(None, EditorView::document(None));
    for _ in 0..20 {
        test.step(Vec::new());
    }
    assert!(
        test.shown(&format!("file-tree.{}.row", mine.id)),
        "the files show though the view block never loads"
    );
    let listed = || {
        let inside = BlockQuery::References(mine.id);
        host.watched_blocks().contains(&inside)
    };
    for opened in [true, false] {
        test.click(format!("file-tree.{}.chevron", mine.id));
        test.run();
        assert_eq!(listed(), opened);
    }
}
