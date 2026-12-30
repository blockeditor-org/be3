use super::*;

use be_block_graph::BlockParent;
use be_type_workspace::FolderContent;

/// A copy would let others read what only its owner does: a diary among the settings is not
/// copied, nor what lies in it, nor the settings, whose copy would lack it.
#[test]
fn what_only_its_owner_reads_is_not_copied() {
    let harness = Harness::start();
    harness.connect();
    let [settings, diary, page] = [(); 3].map(|()| Uuid::now_v7());
    let folder = FolderContent::CONTENT_TYPE;
    for (block, kind, parent, owner_only) in [
        (
            settings,
            be_block_graph::SETTINGS_TYPE,
            BlockParent::Root,
            false,
        ),
        (diary, folder, BlockParent::Block(settings), true),
        (page, folder, BlockParent::Block(diary), false),
    ] {
        create(
            block,
            kind,
            parent,
            be_block_content::BlockMetadata::named("Folder"),
            None,
            owner_only,
        );
    }
    for block in [settings, diary, page] {
        let refused = copied(block, BlockParent::Root).expect_err("only its owner reads it");
        assert!(refused.starts_with("Only you can see"), "{refused}");
    }
}
