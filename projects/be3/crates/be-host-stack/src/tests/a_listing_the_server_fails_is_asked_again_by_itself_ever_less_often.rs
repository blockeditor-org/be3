use super::*;
use crate::worker::reconnect_delay;

/// Nothing else would ask again on a connection that stays up. Meanwhile it goes on saying that it
/// failed, and a person who tries again waits for no clock.
#[test]
fn a_listing_the_server_fails_is_asked_again_by_itself_ever_less_often() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    wait_until("connected", |shared| shared.connected && !shared.arriving);
    let clock = with_stack(|stack| stack.clock.clone()).expect("the stack is running");
    let block = Uuid::new_v4();
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let count = std::sync::Arc::clone(&asked);
    harness.server.fail_reads(Some(std::sync::Arc::new(move |query| {
        let failed = matches!(query, be_block_protocol::Query::Blocks { blocks, contents: false, .. } if blocks.contains(&block));
        if failed {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        failed
    })));
    let asked = || asked.load(std::sync::atomic::Ordering::SeqCst);
    let failed = |times: u32| {
        wait_until("failed", |shared| {
            asked() == times && !shared.graph.fetching()
        });
        assert!(crate::failure(Query::Block(block)).is_some());
    };
    ask_for(vec![Query::Block(block)]);
    failed(1);
    for failures in 0..4 {
        // The shortest wait and the longest there may be.
        let (least, most) = (
            reconnect_delay(failures, 0.0),
            reconnect_delay(failures, 1.0),
        );
        // The worker reckons the wait from its clock, once it handled the failure.
        let now = clock.now();
        wait_until("the next try is due", |shared| {
            (shared.parked.flatten()).is_some_and(|at| (now + least..=now + most).contains(&at))
        });
        clock.advance(least - Duration::from_millis(1));
        crate::flush_and_send();
        assert_eq!(asked(), failures + 1, "it waits first");
        clock.advance(most - least + Duration::from_millis(1));
        failed(failures + 2);
    }

    // Coming back to it leaves what is shown; the person's own try shows that it loads.
    crate::retry_now();
    failed(6);
    crate::try_again();
    failed(7);

    harness.server.fail_reads(None);
    clock.advance(reconnect_delay(6, 1.0));
    wait_until("answered", |shared| shared.graph.ready(Query::Block(block)));
    assert_eq!(crate::failure(Query::Block(block)), None);
}
