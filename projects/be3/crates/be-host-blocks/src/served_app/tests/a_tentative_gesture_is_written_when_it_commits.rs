use super::*;

use be_block_content::LiveEdit;
use be_sdk_type_guest::editor::Gesture;
use be_type_example_counter::{Counter, CounterContent};

/// An editor's tentative gesture, named by its id, is held while an edit outside it is written,
/// and written when it commits; one of its gestures cancelled meanwhile writes nothing
/// (projects/be3/guides/type_modules.md, Tentative gestures).
#[test]
fn a_tentative_gesture_is_written_when_it_commits() {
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

    let add = |amount, gesture| FromEditor::Operate {
        gesture,
        operation: CounterContent::encode_operation(&Counter::add(amount)),
    };
    let gesture = |id, gesture| FromEditor::Gesture { id, gesture };
    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &gesture(1, Gesture::BeginTentative),
    );
    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &gesture(2, Gesture::BeginTentative),
    );
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &add(3, Some(1)));
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &add(7, Some(2)));
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &add(1, None));
    counted(watched, 1);

    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &gesture(2, Gesture::Cancel),
    );
    editor.to_replica(
        watched,
        CounterContent::CONTENT_TYPE,
        &gesture(1, Gesture::Commit),
    );
    counted(watched, 4);
    // Closing cancels no gesture the editor ended.
    editor.close();
    be_host_stack::flush_and_send();
    be_host_stack::open(watched, CounterContent::CONTENT_TYPE);
    counted(watched, 4);
}
