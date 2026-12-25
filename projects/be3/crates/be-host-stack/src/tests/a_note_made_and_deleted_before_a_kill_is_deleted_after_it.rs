use super::*;

use be_block_graph::BlockParent;

/// No head of the folder ever named the note. The start seals the folder's edits, and that head,
/// which lacks the note, says it is deleted.
#[test]
fn a_note_made_and_deleted_before_a_kill_is_deleted_after_it() {
    let mut tree = OfflineTree::start();
    let files = tree.folder(BlockParent::Root, "Files");
    flush_and_send();
    let note = tree.note(files, "Note");
    tree.take_out(files, note);
    kill();

    tree.connect();
    wait_until("read the note as deleted", |shared| {
        shared.graph.get(note).is_some() && shared.graph.deletions().root(note) == Some(note)
    });
}
