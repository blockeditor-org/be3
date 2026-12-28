use super::*;

/// What leads to a block may outlive it, or come before it: opening one that is nowhere says so
/// rather than making a blank one in its place.
#[test]
fn a_block_that_is_nowhere_is_not_made_by_opening_it_and_opens_once_it_is_there() {
    let mut harness = Harness::start();
    harness.connect();
    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    flush();
    let told = crate::with_seen(|seen| seen.unreadable.contains_key(&block));
    assert_eq!(told, Some(false), "the server was not there to say so");

    harness.start_server();
    let told = crate::wait_until("said that it is nowhere", |shared| {
        shared.unreadable.get(&block).cloned()
    });
    assert!(told.gone);
    assert_eq!(told.told, be_block_content::NOWHERE);
    flush_and_send();
    let there = runtime().block_on(async { harness.outside_peer().await.summary(block).await });
    assert!(there.is_err(), "the server has it");
    assert_eq!(status().error, None);

    let _elsewhere = Outside::counter(&harness, block);
    wait_for_count(block, 0);
    wait_until("no longer says so", |shared| {
        !shared.unreadable.contains_key(&block)
    });
}
