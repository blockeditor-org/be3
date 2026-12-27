use be_sdk_type_api::Change;
use be_type_example_counter::CounterContent;

use super::*;

/// A block just made is edited, and an edit undone, in a session this device made up until the
/// server has the block; another is made while the join is out. Its replica is then opened again,
/// on a head holding all but the last, which it is given again: undo and redo go on as before.
#[test]
fn a_new_block_edited_before_its_session_joins_is_undone_after() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = Uuid::new_v4();
        peer.keep_creation(
            block,
            CounterContent::CONTENT_TYPE,
            BlockParent::Root,
            &be_block_content::BlockMetadata::default(),
            false,
        )
        .await
        .expect("the block is kept here");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        let add = |replicas: &mut Replicas<Quiet>, by| {
            // A step of its own, however soon it comes.
            let split = be_sdk_type_guest::editor::FromEditor::Break.encode();
            replicas.relay_from_editor(block, 7, split, std::time::Instant::now());
            add_to_counter(replicas, block, 7, by);
        };
        let step_history = async |replicas: &mut Replicas<Quiet>, change| {
            let changed = replicas.change((&peer, &shared), block, change).await;
            assert!(changed, "a step is there");
            counted(&peer, &shared, replicas, block).await
        };
        for by in [1, 10, 100] {
            add(&mut replicas, by);
        }
        assert_eq!(step_history(&mut replicas, Change::Undo).await, 11);

        replicas.hold_rejoins(true);
        peer.drain(|_| false).await.expect("the creation is sent");
        while !replicas.joining() {
            replicas.created((&peer, &shared));
            step(&peer, &shared, &mut replicas).await;
            drain_all(&peer, &shared, &mut replicas, block).await;
        }
        assert_eq!(step_history(&mut replicas, Change::Redo).await, 111);
        assert_eq!(step_history(&mut replicas, Change::Undo).await, 11);
        add(&mut replicas, 1_000);
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 1_011);

        replicas.hold_rejoins(false);
        joined_after_a_drain(&peer, &shared, &mut replicas, block).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 1_011);
        assert_eq!(step_history(&mut replicas, Change::Undo).await, 11);
        assert_eq!(step_history(&mut replicas, Change::Undo).await, 1);
        assert_eq!(step_history(&mut replicas, Change::Undo).await, 0);
        assert_eq!(step_history(&mut replicas, Change::Redo).await, 1);
        assert_nothing_lost(&shared, &replicas, block);
    });
}
