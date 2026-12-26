use super::*;

/// Typing on, the device writes none of its edits until two seconds after the first it kept,
/// online or not, and then all at once: what it commits meanwhile is for something else (a key it
/// heard of), and does not grow with the edits. Till then it says that it could not end now, which
/// the app writes down as it changes (be-host-core's `keep_clean_mark`): once, not for each edit.
#[test]
fn edits_are_written_together_two_seconds_after_the_first() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    let disk = Disk::of(&harness);
    for (offline, end) in [(false, 21), (true, 41)] {
        harness.relay().offline(offline);
        wait_until("heard whether it is connected", |shared| {
            shared.connected != offline
        });
        written_down(&harness);
        let mut commits = disk.commits();
        let mut others = 0;
        for count in end - 19..=end {
            add(block, 1);
            wait_for_count(block, count);
            wait_until("kept the edit", |shared| shared.undurable == 0);
            assert!(!could_end_now(), "it would say so for each edit");
            let before = std::mem::replace(&mut commits, disk.commits());
            others += usize::from(commits != before);
        }
        assert!(others <= 2, "offline {offline}: {others} for 20 edits");
        assert_eq!(status().unsaved, 0, "it is kept all the same");
        written_down(&harness);
        assert_ne!(
            disk.commits(),
            commits,
            "offline {offline}: they are written"
        );
        wait_until("nothing is yet to be written", |shared| !shared.writing);
        assert!(could_end_now(), "nothing would be lost");
    }
}
