use be_block_protocol::NotifyMode;

use super::*;

/// A call goes to the server as it is made, not as its answer is waited on: two answers awaited the
/// other way round, and one never awaited, leave what the last made of them says.
#[test]
fn calls_reach_the_server_in_the_order_they_were_made() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    wait_until("read the mutes", |shared| shared.reads.mutes.stored > 0);

    let runtime = runtime();
    let first = set_mute(block, NotifyMode::Off);
    let second = set_mute(block, NotifyMode::All);
    assert_eq!(runtime.block_on(second), Ok(()));
    assert_eq!(runtime.block_on(first), Ok(()));
    assert_eq!(crate::mutes(), Some(Vec::new()));

    drop(set_mute(block, NotifyMode::Off));
    assert_eq!(runtime.block_on(list_names(block)).map(|_| ()), Ok(()));
    assert_eq!(crate::mutes(), Some(vec![(block, NotifyMode::Off)]));
}
