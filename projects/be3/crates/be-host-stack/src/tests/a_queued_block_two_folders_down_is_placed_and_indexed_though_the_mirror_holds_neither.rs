use super::*;
use be_block_content::{BlockMetadata, ChildChange};
use be_block_graph::BlockParent;
use be_type_workspace::WorkspaceContent;

/// As a device finds that starts with blocks still queued from before: nothing shows them, so the
/// mirror holds nothing of their way up and reads it a block at a time. On a local account, as a
/// server's tree brings the way up with it.
#[test]
fn a_queued_block_two_folders_down_is_placed_and_indexed_though_the_mirror_holds_neither() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(harness.directory.join("local"))
    };
    start(local());
    let [root, outer, inner, note] = std::array::from_fn(|_| Uuid::new_v4());
    let mut parent = None;
    for block in [root, outer, inner, note] {
        let content_type = match block == note {
            true => CounterContent::CONTENT_TYPE,
            false => WorkspaceContent::CONTENT_TYPE,
        };
        create(
            block,
            content_type,
            parent.map_or(BlockParent::Root, BlockParent::Block),
            BlockMetadata::named("Orchard"),
            None,
            false,
        );
        wait_until("knew its type", |_| is_known(content_type));
        if let Some(parent) = parent {
            let add = ChildChange::Add(block);
            assert!(made(change_child(
                parent,
                WorkspaceContent::CONTENT_TYPE,
                add
            )));
        }
        parent = Some(block);
    }
    flush();
    crate::wait_until("indexed everything", |shared| {
        shared.search.indexed().then_some(())
    });
    stop_and_wait();

    start(local());
    wait_until("the stack runs again", |shared| {
        shared.local && shared.reached
    });
    assert!(
        with_shared(|shared| [outer, inner]
            .iter()
            .all(|folder| shared.graph.get(*folder).is_none()))
        .expect("the stack is running"),
        "something shows the folders"
    );
    with_shared_mut(|shared| shared.search.reread([note]));
    retry_now();
    crate::wait_until("indexed it again", |shared| {
        shared.search.indexed().then_some(())
    });
    assert_eq!(
        with_shared(|shared| shared.search.unplaceable),
        Some(0),
        "the note was not placed"
    );
}
