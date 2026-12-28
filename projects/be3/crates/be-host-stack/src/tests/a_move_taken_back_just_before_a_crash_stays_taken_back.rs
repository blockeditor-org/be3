use super::*;

use be_block_content::{BlockMove, MoveStep, MovedBlock};
use be_sdk_type_guest::editor::{FromEditor, Gesture};

/// A container's part of a move taken back, as its history alone knows how to (its type refuses to
/// take a block in), while the server says nothing. The move's other container goes on once this
/// one answers, so what it did is on the device by then: after a crash, the replica opened on the
/// sealed part, which has no history, does the same.
#[test]
fn a_move_taken_back_just_before_a_crash_stays_taken_back() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    let of = BlockMove {
        id: Uuid::new_v4(),
        blocks: vec![MovedBlock {
            block: Uuid::new_v4(),
            parent: None,
        }],
        from: Some(block),
        to: Some(Uuid::new_v4()),
    };
    let gesture = |gesture| FromEditor::Gesture { id: 1, gesture };
    let mut editor = Editor::<CounterContent>::attach(block);
    for message in [
        gesture(Gesture::BeginMove(of.clone())),
        FromEditor::Operate {
            gesture: Some(1),
            operation: CounterContent::encode_operation(&Counter::add(5)),
        },
        gesture(Gesture::Commit),
    ] {
        editor.send(message);
    }
    wait_for_count(block, 6);
    flush_and_send();

    harness.relay().stall();
    let undone = change_for_move(block, CounterContent::CONTENT_TYPE, of, MoveStep::Undone)
        .expect("its type is known");
    wait_until("it is taken back", |_| undone.answer().is_some());
    assert_eq!(undone.answer(), Some(ChildAnswer::Made));
    crash();
    platform::wait_for_stopped();
    drop(editor);

    harness.relay().offline(true);
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 1);
}
