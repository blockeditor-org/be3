use super::*;

/// The server never says what it did with an edit of another block: the restore goes on, as only
/// what was typed in its own block goes into the version it keeps.
#[test]
fn a_restore_waits_for_no_other_blocks_order() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [block, other] = [(); 2].map(|()| Uuid::new_v4());
    for block in [block, other] {
        make(block, CounterContent::CONTENT_TYPE);
        open(block, CounterContent::CONTENT_TYPE);
        add(block, 5);
        wait_for_count(block, 5);
    }
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();
    add(block, 2);
    wait_for_count(block, 7);
    flush_and_send();

    let mut lost = harness.relay().count(is_submission);
    harness.relay().lose(Some(Arc::new(is_submission)));
    add(other, 1);
    let went = runtime().block_on(lost.wait_for(|lost| *lost > 0)).is_ok();
    assert!(went, "the edit went to the server");
    harness.relay().lose(None);
    assert_eq!(restoring(block, first).join().unwrap(), Ok(()));
    wait_for_count(block, 5);
}
