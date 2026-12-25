use super::*;

use be_block_graph::BlockParent;

#[test]
fn blocks_made_online_just_before_a_kill_are_in_their_folder() {
    let mut tree = OfflineTree::start();
    let files = tree.folder(BlockParent::Root, "Files");
    tree.note(files, "First");
    tree.note(files, "Second");
    kill();
    tree.connect();
    tree.check("after the kill");
    sent_what_was_left();
    tree.check("once sent");
    stop();
    tree.check_elsewhere();
}
