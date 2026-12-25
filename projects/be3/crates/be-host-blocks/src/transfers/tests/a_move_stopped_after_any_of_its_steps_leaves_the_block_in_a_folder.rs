use be_host_stack::{Owner, Query};

use super::*;

/// The app is killed as the move asks its destination, as it asks its source, and once it is
/// done: the next start finds the block in one of the folders at least, and so does another
/// device.
#[test]
fn a_move_stopped_after_any_of_its_steps_leaves_the_block_in_a_folder() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    for step in ["adding to its destination", "taking out of its source", ""] {
        let (from, to) = (folder("From"), folder("To"));
        let (mut transfers, mut host) = (Transfers::default(), Typed::default());
        let note = note_in(from, &mut transfers, &mut host);
        let shown = [from, to, note].map(Query::Block).to_vec();
        be_host_stack::want(Owner::Host, shown.clone());
        be_host_stack::flush_and_send();

        let source = SidebarDragSource::Block(from);
        transfers.queue_move(&mut host, note, NOTE, source, to, false);
        step_until(&mut transfers, &mut host, "came to the step", |stages| {
            stages.contains(step) && (!step.is_empty() || stages.is_empty())
        });
        be_host_stack::crash();
        be_host_stack::stop_and_wait();

        harness.connect();
        be_host_stack::want(Owner::Host, shown);
        for folder in [from, to] {
            be_host_stack::hold(folder, FolderContent::CONTENT_TYPE);
        }
        be_host_stack::wait_until("a folder lists the note", |shared| {
            let graph = &shared.graph;
            let parent = graph.get(note)?.parent?.block()?;
            let holds = graph.get(parent)?.contents().contains(&note);
            (holds && graph.deletions().root(note).is_none()).then_some(())
        });
        be_host_stack::flush_and_send();
        assert!(listed_elsewhere(&harness, &[from, to], note), "{step}");
    }
}

/// Whether another device reads that one of `folders` lists `note`, and that it is its parent.
fn listed_elsewhere(harness: &be_host_testing::Harness, folders: &[Uuid], note: Uuid) -> bool {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    runtime.block_on(async {
        let store = be_block_store::MemoryStore::new();
        let peer = be_block_client::Peer::connect(harness.outside_config(), store)
            .await
            .expect("another device signs in");
        let parent = peer.summary(note).await.expect("the note is there").parent;
        let mut listed = false;
        for folder in folders {
            let read = peer.open::<FolderContent>(*folder).await;
            let read = read.expect("the folder opens").expect("it has content");
            listed |= parent == Some(BlockParent::Block(*folder))
                && FolderContent::references(&read).contains(&note);
        }
        listed
    })
}
