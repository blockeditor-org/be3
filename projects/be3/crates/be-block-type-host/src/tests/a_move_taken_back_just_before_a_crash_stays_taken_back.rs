use std::time::Instant;

use be_block_content::{BlockContent, BlockMove, LiveEdit, MoveStep};
use be_sdk_type_api::{Change, Changed};
use be_sdk_type_guest::editor::{FromEditor, Gesture};
use be_type_example_counter::{Counter, CounterContent};

use super::*;

/// A container's part of a move taken back, as its history alone knows how to: its type refuses
/// to take a block in. The other container goes on once this one answers, so what it did is kept
/// by then. After a crash, the replica opened again on the sealed edit has no history, and does the
/// same.
#[test]
fn a_move_taken_back_just_before_a_crash_stays_taken_back() {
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
        peer.detach();
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        let of = BlockMove {
            id: Uuid::new_v4(),
            blocks: Vec::new(),
            from: Some(block),
            to: Uuid::new_v4(),
        };
        let gesture = |gesture| FromEditor::Gesture { id: 1, gesture };
        for message in [
            gesture(Gesture::BeginMove(of.clone())),
            FromEditor::Operate {
                gesture: Some(1),
                operation: CounterContent::encode_operation(&Counter::add(5)),
            },
            gesture(Gesture::Commit),
        ] {
            replicas.relay_from_editor(block, 7, message.encode(), Instant::now());
        }
        replicas.pump((&peer, &shared)).await;
        replicas.keep_all((&peer, &shared)).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 5);

        let undone = replicas
            .change_answered(
                block,
                Change::Move {
                    of,
                    step: MoveStep::Undone,
                    into: true,
                    made: None,
                },
            )
            .expect("it is open");
        let mut undone = std::pin::pin!(undone);
        let undone = loop {
            match futures_util::FutureExt::now_or_never(undone.as_mut()) {
                Some(changed) => break changed,
                None => {
                    replicas.pump((&peer, &shared)).await;
                }
            }
        };
        assert!(matches!(undone, Some(Changed::Moved(_))), "{undone:?}");
        // It crashes as the answer is heard.
        drop(replicas);

        let mut replicas = Replicas::new(test_modules(modules_clock).await);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens again");
        replicas.pump((&peer, &shared)).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 0);
    });
}
