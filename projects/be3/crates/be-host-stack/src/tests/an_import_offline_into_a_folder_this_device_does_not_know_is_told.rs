use super::*;

use be_block_client::transfer::SavedBlock;
use be_block_graph::BlockParent;
use be_type_workspace::FolderContent;

/// With the server gone, nothing is kept of an import into a folder this device was never told of,
/// so the person hears of it.
#[test]
fn an_import_offline_into_a_folder_this_device_does_not_know_is_told() {
    let mut tree = OfflineTree::start();
    tree.leave();
    let file = be_block_client::transfer::encode(vec![SavedBlock {
        id: Uuid::now_v7(),
        block_type: FolderContent::CONTENT_TYPE,
        parent: None,
        metadata: be_block_content::BlockMetadata::named("Imported"),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    }]);
    import(&file, BlockParent::Block(Uuid::new_v4()), None).expect("the file imports");
    let told = noticed("imported");
    assert!(told.contains("no connection"), "{told}");
}
