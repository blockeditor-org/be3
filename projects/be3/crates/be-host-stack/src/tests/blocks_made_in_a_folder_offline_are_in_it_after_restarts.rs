use super::*;

use be_block_graph::BlockParent;

/// The folder's own commit waits in the outbox, which no summary of it names: read at the head
/// the server gave, the folder would lack what was made in it, which would read as deleted.
#[test]
fn blocks_made_in_a_folder_offline_are_in_it_after_restarts() {
    let mut tree = OfflineTree::start();
    let folder = tree.folder(BlockParent::Root, "Files");
    tree.note(folder, "Made online");
    tree.leave();
    tree.note(folder, "Made offline");
    tree.stays(quit);
}
