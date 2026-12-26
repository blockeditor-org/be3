use super::*;

use be_block_graph::BlockParent;

#[test]
fn blocks_made_offline_just_before_a_kill_are_in_their_folder() {
    let mut tree = OfflineTree::start();
    let files = tree.folder(BlockParent::Root, "Files");
    tree.note(files, "Made online");
    tree.leave();
    tree.note(files, "Made offline");
    let inside = tree.folder(BlockParent::Block(files), "Folder made offline");
    tree.note(inside, "In it");
    tree.stays(kill);
}
