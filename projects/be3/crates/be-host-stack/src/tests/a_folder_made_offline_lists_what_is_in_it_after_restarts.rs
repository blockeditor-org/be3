use super::*;

use be_block_graph::BlockParent;

/// The server cannot be asked what a folder it lacks references: this device reads it from the
/// folder's content.
#[test]
fn a_folder_made_offline_lists_what_is_in_it_after_restarts() {
    let mut tree = OfflineTree::start();
    let files = tree.folder(BlockParent::Root, "Files");
    tree.leave();
    let inside = tree.folder(BlockParent::Block(files), "Made offline");
    tree.note(inside, "In it");
    let top = tree.folder(BlockParent::Root, "Made offline at the top");
    tree.note(top, "In that");
    tree.stays(quit);
}
