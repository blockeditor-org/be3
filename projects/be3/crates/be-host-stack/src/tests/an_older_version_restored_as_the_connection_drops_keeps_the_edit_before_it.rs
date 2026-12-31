use super::*;

/// A restore is asked as the connection goes, with an edit before it the server never answered, or
/// itself sent and never answered: it is made all the same, and the edit is in what it kept. One
/// made then, the connection gone, is as any made offline. Online again each is there once.
#[test]
fn an_older_version_restored_as_the_connection_drops_keeps_the_edit_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    // History keeps a state per minute, so each saved state below is a minute after the last.
    let start = be_block_commit::now_milliseconds();
    let mut minutes = 0;
    let mut a_minute_passes = move || {
        minutes += 1;
        be_block_commit::pin_now(Some(start + minutes * be_block_commit::MINUTE));
    };
    a_minute_passes();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();
    let asked = [is_submission, is_replacement];
    let cases = asked.into_iter().flat_map(|asked| {
        let each = Unanswered::EACH.into_iter();
        each.map(move |unanswered| (asked, unanswered))
    });
    for (case, (asked, unanswered)) in cases.enumerate() {
        let edit = 10 << (2 * case);
        a_minute_passes();
        let mut restored = None;
        unanswered.cut_off_at(&harness, asked, || {
            add(block, edit);
            wait_for_count(block, 5 + edit);
            restored = Some(restoring(block, first));
        });
        let restored = restored.map(|restored| restored.join().unwrap());
        assert_eq!(restored, Some(Ok(())), "case {case}");
        wait_for_count(block, 5);
        a_minute_passes();
        add(block, edit + 1);
        wait_for_count(block, 6 + edit);
        assert_eq!(restoring(block, first).join().unwrap(), Ok(()));
        wait_for_count(block, 5);

        unanswered.back(&harness);
        wait_for_count(block, 5);
        for held in [5 + edit, 6 + edit] {
            assert!(a_version_holds(block, held), "case {case}: {held}");
        }
        assert_eq!(count_elsewhere(&harness, block), Some(5), "case {case}");
    }
}
