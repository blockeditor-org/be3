use super::*;

use be_block_content::LiveEdit;
use be_sdk_type_guest::editor::EditorOperation;
use be_type_example_counter::{Counter, CounterContent};

fn operations(sent: &[ToEditor]) -> Vec<EditorOperation> {
    sent.iter()
        .flat_map(|message| match message {
            ToEditor::Operations(operations) => operations.clone(),
            _ => Vec::new(),
        })
        .collect()
}

/// An editor's replica is sent its block's snapshot once, then the operations that land on it:
/// its own, and the host's, each unsettled until the server orders it.
#[test]
fn after_the_first_snapshot_an_editor_is_sent_operations() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    editor.to_replica(block, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
    let sent = editor.from_replica_until(block, |sent| {
        sent.iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    });
    assert!(operations(&sent).is_empty());

    let own = CounterContent::encode_operation(&Counter::add(2));
    editor.to_replica(
        block,
        CounterContent::CONTENT_TYPE,
        &FromEditor::Operate {
            gesture: None,
            operation: own.clone(),
        },
    );
    counted(block, 2);
    let sent = editor.from_replica_until(block, |sent| !operations(sent).is_empty());
    assert_eq!(
        operations(&sent),
        [EditorOperation {
            landed: be_block_content::Landed::On {
                operation: own,
                // Its own edit stays unsettled until the server's order holds it.
                unsettled: 1,
            },
            mine: true,
        }]
    );

    // Once the server orders the editor's edit the block owes a seal, so the host's edit below
    // is the only one of this device's the server lacks.
    be_host_stack::wait_until("the server ordered the editor's edit", |shared| {
        (shared.owing > 0).then_some(())
    });
    let elsewhere = CounterContent::encode_operation(&Counter::add(5));
    be_host_stack::operate(block, elsewhere.clone());
    counted(block, 7);
    let sent = editor.from_replica_until(block, |sent| !operations(sent).is_empty());
    assert_eq!(
        operations(&sent),
        [EditorOperation {
            landed: be_block_content::Landed::On {
                operation: elsewhere,
                // The host's edit is this device's too: unsettled until the server orders it.
                unsettled: 1,
            },
            mine: false,
        }]
    );
    assert!(editor.from_replica(block).is_empty());
}
