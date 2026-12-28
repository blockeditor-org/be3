use super::*;

use be_block_content::LiveEdit;
use be_type_example_counter::{Counter, CounterContent};

/// An editor that opens is sent its own content once, and that of another block it reads once,
/// the first time and as it opens again, though it shows itself there too. One that asks again
/// is sent it again.
#[test]
fn opening_a_block_sends_its_editor_the_content_once() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [own, other] = std::array::from_fn(|_| {
        let block = Uuid::new_v4();
        be_host_stack::create(
            block,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::default(),
            None,
            false,
        );
        block
    });
    be_host_stack::flush_and_send();
    // Counts the snapshots `block` was sent until an edit made after them came back.
    let mut count = 0;
    let mut snapshots = |editor: &mut Editor, block: Uuid| {
        count += 1;
        editor.to_replica(
            block,
            CounterContent::CONTENT_TYPE,
            &FromEditor::Operate {
                gesture: None,
                operation: CounterContent::encode_operation(&Counter::add(count)),
            },
        );
        let sent = editor.from_replica_until(block, |sent| {
            sent.iter()
                .any(|message| matches!(message, ToEditor::Operations(_)))
        });
        sent.iter()
            .filter(|message| matches!(message, ToEditor::Snapshot(_)))
            .count()
    };
    for _ in ["first", "again"] {
        let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
        for block in [own, other] {
            editor.to_replica(block, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
            editor.to_replica(
                block,
                CounterContent::CONTENT_TYPE,
                &FromEditor::ShowPresence {
                    kind: Uuid::from_u128(1),
                    value: Some(vec![1]),
                },
            );
            assert_eq!(snapshots(&mut editor, block), 1);
            editor.to_replica(block, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
            assert_eq!(snapshots(&mut editor, block), 1);
        }
        // An editor that opens while the block still closes for the last one is sent its edit in the
        // snapshot, not by itself.
        be_host_stack::flush_and_send();
        editor.served.close_all();
        be_host_stack::wait_until("the blocks let go of", |shared| {
            (!shared.blocks.contains_key(&own) && !shared.blocks.contains_key(&other)).then_some(())
        });
    }
}
