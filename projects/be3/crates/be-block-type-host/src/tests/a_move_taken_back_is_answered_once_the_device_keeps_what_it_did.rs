use super::*;

use be_block_content::{BlockMove, LiveEdit, MoveStep, MovedBlock};
use be_sdk_type_api::{Change, Changed};
use be_sdk_type_guest::editor::{FromEditor, Gesture};
use be_type_example_counter::{Counter, CounterContent};

/// The move's other container lets go once this one answers: while the device fails to keep what
/// taking the move back did here, it answers nothing.
#[test]
fn a_move_taken_back_is_answered_once_the_device_keeps_what_it_did() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        let editor = 7;
        replicas.attach(block, editor, true);
        let of = BlockMove {
            id: Uuid::from_u128(1),
            blocks: vec![MovedBlock {
                block: Uuid::from_u128(2),
                parent: None,
            }],
            from: Some(block),
            to: Some(Uuid::from_u128(3)),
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
            replicas.relay_from_editor(block, editor, message.encode(), std::time::Instant::now());
        }
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 5);

        replicas.fail_keeps(block, true);
        let undo = Change::Move {
            of,
            step: MoveStep::Undone,
            into: true,
            made: None,
        };
        let answered = replicas.change_answered(block, undo);
        let mut answered = tokio::spawn(answered.expect("the counter is open"));
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 0);
        for _ in 0..3 {
            replicas.pump((&peer, &shared)).await;
            tokio::task::yield_now().await;
        }
        assert!(!answered.is_finished(), "nothing keeps what it did");

        replicas.fail_keeps(block, false);
        replicas.pump((&peer, &shared)).await;
        let answer = (&mut answered).await.expect("it is answered");
        assert!(matches!(answer, Some(Changed::Moved(_))), "{answer:?}");
    });
}
