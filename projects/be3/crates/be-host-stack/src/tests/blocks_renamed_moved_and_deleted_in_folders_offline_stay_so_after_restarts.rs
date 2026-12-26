use super::*;

use be_block_graph::BlockParent;

#[test]
fn blocks_renamed_moved_and_deleted_in_folders_offline_stay_so_after_restarts() {
    let mut tree = OfflineTree::start();
    let from = tree.folder(BlockParent::Root, "From");
    let to = tree.folder(BlockParent::Root, "To");
    let renamed = tree.note(from, "Renamed");
    let moved = tree.note(from, "Moved");
    let deleted = tree.note(from, "Deleted");
    tree.leave();
    tree.rename(renamed, "Renamed offline");
    tree.move_block(moved, from, to);
    tree.take_out(from, deleted);
    tree.stays(quit);
}
