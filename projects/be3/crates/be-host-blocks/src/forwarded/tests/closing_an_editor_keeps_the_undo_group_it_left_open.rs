use super::*;

use be_block_content::LiveEdit;
use be_sdk_type_guest::editor::Gesture;
use be_type_example_counter::{Counter, CounterContent};

/// An undo group an editor left open when it closes is kept: its edits were written as they
/// were made.
#[test]
fn closing_an_editor_keeps_the_undo_group_it_left_open() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let own = Uuid::new_v4();
    let watched = Uuid::new_v4();
    be_host_stack::create(
        watched,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
    counted(watched, 0);

    let add = |amount| CounterContent::encode_operation(&Counter::add(amount));
    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &FromEditor::Operate {
            gesture: None,
            operation: add(2),
        },
    );
    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &FromEditor::Gesture {
            id: 0,
            gesture: Gesture::Begin,
        },
    );
    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &FromEditor::Operate {
            gesture: Some(0),
            operation: add(3),
        },
    );
    counted(watched, 5);

    // The group's edits were written as they were made: closing commits it as one step.
    editor.close();
    be_host_stack::flush_and_send();
    be_host_stack::open(watched, CounterContent::CONTENT_TYPE);
    counted(watched, 5);
}
