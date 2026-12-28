use super::*;

/// What is typed into a block while its join is out waits for it to open (`EarlyOpening`). A flush
/// sent then answers once the block has opened and the edit is sealed: answered before, it said
/// that nothing would be lost, and left the edit owed until a quiet spell, which a held clock never
/// brings.
#[test]
fn a_flush_waits_for_an_edit_sent_to_a_block_still_opening() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect_personal();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 4);
    wait_for_count(block, 4);
    flush_and_send();
    close(block);
    wait_until("closed the counter", |shared| {
        !shared.blocks.contains_key(&block)
    });

    harness.relay().hold_answers(true);
    let mut editor = Editor::<CounterContent>::attach(block);
    editor.send(be_sdk_type_guest::editor::FromEditor::Operate {
        gesture: None,
        operation: CounterContent::encode_operation(&Counter::add(2)),
    });
    let (flushed, answer) = std::sync::mpsc::channel();
    crate::send_flush(move |unsaved| {
        let _ = flushed.send(unsaved);
    });
    wait_until("counted the edit unsaved", |shared| shared.undurable > 0);
    assert!(answer.try_recv().is_err(), "the flush waits for the edit");

    harness.relay().hold_answers(false);
    editor.wait("the block opens with the edit", |counter| {
        counter.root().value() == 6
    });
    assert_eq!(answer.recv(), Ok(0), "nothing is lost once it answers");
    wait_until("the server holds the edit", |shared| {
        shared.unsynced().is_empty()
    });
}
