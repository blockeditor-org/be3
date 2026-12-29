use super::*;

/// Another device saves a damaged version of a block edited here offline. Each drain meets it
/// again: the person hears of it once, and the menu says that the changes wait here.
#[test]
fn what_does_not_combine_with_a_damaged_version_is_told_once_and_waits() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    let other = Device::past_the_relay(&harness);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    add(block, 1);
    wait_for_count(block, 2);
    flush();
    wait_until("kept the edit", |shared| shared.waiting > 0);
    crate::close(block);
    wait_until("closed it", |shared| !shared.blocks.contains_key(&block));
    other.overwrite(block, CounterContent::CONTENT_TYPE, Damaged.encode());
    harness.relay().offline(false);
    retry_now();

    let told = noticed("What you changed stays on this device");
    be_host_base::notices::clear();
    let drains = with_shared(|shared| shared.progress.drains).expect("the stack runs");
    send(Command::Sync);
    wait_until("met it again", |shared| {
        shared.progress.drains > drains && !shared.draining
    });
    assert_eq!(notices_about("What you changed"), [""; 0], "told again");
    wait_until("the menu says so", |shared| {
        shared.waiting > 0 && shared.sync_error.as_ref() == Some(&told)
    });

    other.overwrite(
        block,
        CounterContent::CONTENT_TYPE,
        CounterContent::default().encode(),
    );
    wait_until("says no more of it once nothing waits", |shared| {
        shared.waiting == 0 && shared.sync_error.is_none()
    });
}
