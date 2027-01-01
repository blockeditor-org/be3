use super::*;

/// An edit the server never answered as the connection went is still this peer's to undo once
/// online again, whether the server had it or not: undone it is gone everywhere, redone it is
/// there once.
#[test]
fn an_edit_never_answered_is_undone_once_its_merge_lands() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    // Edits as an editor makes them, which undo steps back through.
    let mut editor = Editor::<CounterContent>::attach(block);
    let mut expected = 1;
    for (unanswered, by) in Unanswered::EACH.into_iter().zip([10, 200, 3000]) {
        unanswered.cut_off(&harness, || {
            editor.send(be_sdk_type_guest::editor::FromEditor::Operate {
                gesture: None,
                operation: CounterContent::encode_operation(&Counter::add(by)),
            });
        });
        wait_for_count(block, expected + by);
        unanswered.back(&harness);
        wait_for_count(block, expected + by);

        undo(block);
        wait_for_count(block, expected);
        flush_and_send();
        let elsewhere = count_elsewhere(&harness, block);
        assert_eq!(elsewhere, Some(expected), "{unanswered:?}, undone");

        redo(block);
        expected += by;
        wait_for_count(block, expected);
        flush_and_send();
        let elsewhere = count_elsewhere(&harness, block);
        assert_eq!(elsewhere, Some(expected), "{unanswered:?}, redone");
    }
}
