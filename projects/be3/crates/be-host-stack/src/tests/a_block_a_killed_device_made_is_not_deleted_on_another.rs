use super::*;

use be_block_graph::BlockParent;

/// The device is killed before its folder's edit is in any head. Another device has the notes as
/// children the folder is yet to place, whether or not it reads the folder's head, and finds
/// them in the folder once it opens it.
#[test]
fn a_block_a_killed_device_made_is_not_deleted_on_another() {
    let mut tree = OfflineTree::start();
    let files = tree.folder(BlockParent::Root, "Files");
    let first = tree.note(files, "First");
    flush_and_send();
    let second = tree.note(files, "Second");
    wait_until("sent the second note", |shared| {
        shared.waiting == 0 && !shared.draining && shared.undurable == 0
    });
    kill();

    let elsewhere = tree.harness.directory.join("another device");
    tree.harness.directory = elsewhere;
    tree.harness.connect();
    ask_for(vec![
        Query::References(files),
        Query::Block(second),
        Query::Detached,
    ]);
    wait_until("read the folder's head", |shared| {
        let folder = shared.graph.get(files);
        folder.is_some_and(|folder| folder.refers_to(first) == Some(true))
            && shared.graph.get(second).is_some()
            && shared.graph.ready(Query::Detached)
    });
    with_shared(|shared| {
        assert_eq!(shared.graph.deletions().root(second), None);
        assert!(shared.graph.query(Query::Detached).is_empty());
        let folder = shared.graph.get(files).expect("the folder is known");
        assert_eq!(folder.refers_to(second), Some(false), "it is not placed");
    })
    .expect("the stack runs");

    open(files, be_type_workspace::FolderContent::CONTENT_TYPE);
    wait_until("found it in the folder", |shared| {
        let listed = shared.graph.query(Query::References(files));
        listed.iter().map(|node| node.id).eq([first, second])
    });
}
