use super::*;

use be_block_content::LiveEdit;
use be_sdk_type_guest::editor::EditorOperation;
use be_type_example_counter::{Counter, CounterContent};

/// An editor holds a block other than its own, reads it and edits it; once it lets go of it,
/// and of a block of a type no module has, the stack lets go of the other block and keeps its
/// own.
#[test]
fn an_editor_can_read_and_edit_a_block_it_watches() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let own = made(CounterContent::CONTENT_TYPE);
    let other = Uuid::new_v4();
    be_host_stack::create(
        other,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    editor.to_replica(own, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
    counted(own, 0);

    let unknown = Uuid::new_v4();
    editor.replica(unknown, Uuid::from_u128(0xdead_beef));
    editor.to_replica(other, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
    counted(other, 0);
    let sent = editor.from_replica_until(other, |sent| !sent.is_empty());
    assert!(matches!(sent.as_slice(), [ToEditor::Snapshot(_)]));

    let add = CounterContent::encode_operation(&Counter::add(3));
    editor.to_replica(
        other,
        CounterContent::CONTENT_TYPE,
        &FromEditor::Operate {
            gesture: None,
            operation: add.clone(),
        },
    );
    counted(other, 3);
    let sent = editor.from_replica_until(other, |sent| !sent.is_empty());
    assert_eq!(
        sent,
        [ToEditor::Operations(vec![EditorOperation {
            landed: be_block_content::Landed::On {
                operation: add,
                // Its own edit stays unsettled until the server's order holds it.
                unsettled: 1,
            },
            mine: true,
        }])]
    );

    editor.drop_replica(other);
    editor.drop_replica(unknown);
    be_host_stack::wait_until("let go of the other block", |shared| {
        (!shared.blocks.contains_key(&other)).then_some(())
    });
    assert!(be_host_stack::content(own).is_some());
}
