use std::time::Instant;

use be_block_content::{BlockContent, LiveEdit};
use be_sdk_type_guest::editor::FromEditor;
use be_type_example_counter::{Counter, CounterContent};

use super::*;

fn add(replicas: &mut Replicas<Quiet>, block: Uuid, by: i64) {
    let message = FromEditor::Operate {
        gesture: None,
        operation: CounterContent::encode_operation(&Counter::add(by)),
    };
    replicas.relay_from_editor(block, 7, message.encode(), Instant::now());
}

async fn count(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) -> i64 {
    let bytes = replicas
        .content((peer, shared), block)
        .await
        .expect("the counter is open");
    CounterContent::decode(&bytes)
        .expect("the counter decodes")
        .root()
        .value()
}

/// The device lets go of an open replica's kept edits while it stays open (as discarding,
/// expiring or forgetting them does), and an edit is made after: the next keep finds nothing
/// kept to add it to and keeps the replica's edits whole, so the replica opened again after a
/// crash holds every edit, not the last alone without those it builds on.
#[test]
fn edits_kept_again_after_the_device_let_go_of_them_open_whole_after_a_crash() {
    let clock = be_block_client::Clock::manual();
    let modules_clock = clock.clone();
    with_test_types_on(clock, |peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        peer.save(block, &CounterContent::default(), None)
            .await
            .expect("the counter is published");
        // Offline, so the edits stay the device's to keep.
        peer.detach();
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        add(&mut replicas, block, 1);
        replicas.pump((&peer, &shared)).await;
        replicas.keep_all((&peer, &shared)).await;
        assert!(peer.open_edits(block).is_some(), "the first edit is kept");

        peer.set_aside_open_edits(block)
            .expect("the device lets go of what it kept");
        add(&mut replicas, block, 10);
        replicas.pump((&peer, &shared)).await;
        replicas.keep_all((&peer, &shared)).await;
        assert_eq!(count(&peer, &shared, &mut replicas, block).await, 11);
        drop(replicas);

        let mut replicas = Replicas::new(test_modules(modules_clock).await);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens again");
        replicas.pump((&peer, &shared)).await;
        assert_eq!(
            count(&peer, &shared, &mut replicas, block).await,
            11,
            "every edit the replica held is kept, the first among them"
        );
    });
}
