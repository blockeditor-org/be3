use super::*;

use be_block_content::LiveEdit;
use be_sdk_type_guest::editor::Gesture;
use be_type_example_counter::{Counter, CounterContent};

/// The tentative gestures an editor left open when it goes, two here (two fingers), are each
/// cancelled, and their held edits are never written (projects/be3/guides/type_modules.md, Tentative gestures).
#[test]
fn closing_an_editor_drops_the_tentative_gesture_it_left_open() {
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
    for id in [4, 9] {
        editor.to_replica(
            watched,
            CounterContent::CONTENT_TYPE,
            &FromEditor::Gesture {
                id,
                gesture: Gesture::BeginTentative,
            },
        );
    }
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &add(3, Some(4)));
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &add(5, Some(9)));
    editor.to_replica(watched, CounterContent::CONTENT_TYPE, &add(2, None));
    // Held: shown to the editors, but never written, so closing leaves no trace of them.
    counted(watched, 2);
    editor.close();
    be_host_stack::flush_and_send();
    be_host_stack::open(watched, CounterContent::CONTENT_TYPE);
    counted(watched, 2);
}
