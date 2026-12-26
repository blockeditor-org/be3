use super::*;

use be_block_graph::BlockParent;

/// The device is killed before its folder's edit is in any head: the server had the folder before
/// it opened, the folder joined its session before the edit and nothing was flushed, as an edit
/// from before a join, or made as this device learns that the server has the block, or right after
/// a flush may be sealed at once. Another device has the note as a child the folder is yet to place,
/// though it read the folder's head, and finds it in the folder once it opens it.
#[test]
fn a_block_a_killed_device_made_is_not_deleted_on_another() {
    let mut tree = OfflineTree::start();
    let files = tree.folder(BlockParent::Root, "Files");
    let sent = |shared: &Shared| shared.waiting == 0 && !shared.draining && shared.undurable == 0;
    wait_until("sent the folder", sent);
    open(files, be_type_workspace::FolderContent::CONTENT_TYPE);
    wait_until("joined the folder's session", |shared| {
        shared.joined.contains(&files)
    });
    let note = tree.note(files, "Note");
    wait_until("sent the note", sent);
    kill();

    let elsewhere = tree.harness.directory.join("another device");
    tree.harness.directory = elsewhere;
    tree.harness.connect();
    ask_for(vec![
        Query::References(files),
        Query::Block(note),
        Query::Detached,
    ]);
    wait_until("read the folder's head", |shared| {
        let folder = shared.graph.get(files);
        folder.is_some_and(|folder| folder.refers_to(note).is_some())
            && shared.graph.get(note).is_some()
            && shared.graph.ready(Query::Detached)
    });
    with_shared(|shared| {
        assert_eq!(shared.graph.deletions().root(note), None);
        assert!(shared.graph.query(Query::Detached).is_empty());
        let folder = shared.graph.get(files).expect("the folder is known");
        assert_eq!(folder.refers_to(note), Some(false), "it is not placed");
    })
    .expect("the stack runs");

    open(files, be_type_workspace::FolderContent::CONTENT_TYPE);
    wait_until("found it in the folder", |shared| {
        let listed = shared.graph.query(Query::References(files));
        listed.iter().map(|node| node.id).eq([note])
    });
}
