use super::*;

use be_block_graph::BlockParent;
use be_type_workspace::FolderContent;

/// A workspace someone shares holds a diary only they read: a copy cannot take it along, and says
/// so.
#[test]
fn a_copy_says_that_it_links_to_what_the_account_cannot_open() {
    let harness = Harness::start();
    let shared = SharedWorkspace::new(&harness, false);
    copied(shared.block, BlockParent::Root).expect("all of it is copied");
    assert_eq!(notices_about("The copy of"), [""; 0]);

    let mut parent = BlockParent::Block(shared.block);
    for (kind, owner_only) in [
        (be_block_graph::SETTINGS_TYPE, false),
        (FolderContent::CONTENT_TYPE, true),
    ] {
        let name = be_block_content::BlockMetadata::named("Diary");
        let made = shared
            .peer
            .create_block(Uuid::now_v7(), kind, parent, &name, owner_only);
        parent = BlockParent::Block(shared.runtime.block_on(made).expect("it is made").id);
    }
    copied(shared.block, BlockParent::Root).expect("the rest of it is copied");
    assert!(noticed("The copy of").ends_with("which you can't open."));
}
