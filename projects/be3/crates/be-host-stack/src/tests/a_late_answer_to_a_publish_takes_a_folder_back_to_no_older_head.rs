use super::*;
use be_block_content::ChildChange;
use be_block_graph::BlockParent;
use be_type_text::TextContent;
use be_type_workspace::FolderContent;

/// The folder's replica closed on a newer head before the answer to an older one's publish was
/// taken: put back to that one, the folder was read without the note put in it since, which showed
/// as deleted.
#[test]
fn a_late_answer_to_a_publish_takes_a_folder_back_to_no_older_head() {
    let harness = Harness::start();
    harness.connect();
    wait_until("knew the folder's type", |_| {
        is_known(FolderContent::CONTENT_TYPE)
    });
    let folder = made_in(BlockParent::Root, FolderContent::CONTENT_TYPE, "Folder");
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    let put_note = |name| {
        let note = made_in(BlockParent::Block(folder), TextContent::CONTENT_TYPE, name);
        assert!(made(change_child(
            folder,
            FolderContent::CONTENT_TYPE,
            ChildChange::Add(note)
        )));
        note
    };
    let sent = || {
        flush_and_send();
        wait_until("the folder's replica closed", |shared| {
            !shared.replica_heads.contains_key(&folder)
        });
        peer.local_head(folder).expect("the folder has a head")
    };
    put_note("First");
    let answered = sent();
    let second = put_note("Second");
    assert_ne!(sent(), answered);

    with_shared_mut(|shared| worker::published(&peer, shared, folder, answered));

    with_shared(|shared| {
        let node = shared.graph.get(folder).expect("the folder is known");
        assert_eq!(node.head, peer.local_head(folder));
        assert_eq!(shared.graph.deletions().root(second), None);
    })
    .expect("the stack runs");
}

fn made_in(parent: BlockParent, content_type: Uuid, name: &str) -> Uuid {
    let block = Uuid::new_v4();
    let metadata = be_block_content::BlockMetadata::named(name);
    create(block, content_type, parent, metadata, None, false);
    block
}
