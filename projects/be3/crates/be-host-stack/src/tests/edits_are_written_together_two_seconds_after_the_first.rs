use super::*;

/// Typing on, the device writes none of its edits until two seconds after the first it kept,
/// online or not, and then all at once: what it commits meanwhile is for something else (a key it
/// heard of), and does not grow with the edits. An edit that waits is no work under way, which the
/// app would write down in a commit of its own (be-host-core's `keep_clean_mark`).
#[test]
fn edits_are_written_together_two_seconds_after_the_first() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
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
        let started = disk.commits();
        let mut commits = started;
        let mut others = 0;
        for count in end - 19..=end {
            add(block, 1);
            wait_for_count(block, count);
            wait_until("kept the edit", |shared| shared.undurable == 0);
            let before = std::mem::replace(&mut commits, disk.commits());
            others += usize::from(commits != before);
        }
        assert!(others <= 2, "offline {offline}: {others} for 20 edits");
        wait_until("did all it was asked", |shared| shared.pending() == 0);
        assert!(could_end_now(), "it is kept all the same");
        written_down(&harness);
        // By the commit they waited for, or along with one for something else.
        assert_ne!(
            disk.commits(),
            started,
            "offline {offline}: they are written"
        );
    }
}
