use super::*;

/// Content put in place of a block's own while the server has yet to answer an edit, the
/// connection gone, replaces that edit too, which its history keeps: online again, the edit does
/// not come on top.
#[test]
fn a_block_replaced_as_the_connection_drops_keeps_the_edit_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    for (unanswered, edit) in Unanswered::EACH.into_iter().zip([10, 200, 3000]) {
        add(block, 5);
        wait_for_count(block, 5);
        flush_and_send();

        unanswered.cut_off(&harness, || add(block, edit));
        wait_for_count(block, 5 + edit);
        let blank = CounterContent::default().written();
        replace(block, CounterContent::CONTENT_TYPE, blank);
        wait_for_count(block, 0);

        unanswered.back(&harness);
        wait_for_count(block, 0);
        assert!(a_version_holds(block, 5 + edit), "{unanswered:?}");
        assert_eq!(notices_about("changed"), [""; 0], "{unanswered:?}");
        assert_eq!(count_elsewhere(&harness, block), Some(0), "{unanswered:?}");
    }
}
