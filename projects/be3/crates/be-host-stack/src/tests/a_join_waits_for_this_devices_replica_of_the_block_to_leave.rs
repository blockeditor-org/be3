use super::*;

use crate::testing::next_hosted;

/// An editor here that joins a hosted block as a Join member while this device's replica of the
/// block is open waits for the replica to close and leave before it joins: the server knows one
/// member per connection, so a join beside the replica would take it out of the session, and
/// its leave would take the Join member out after (projects/be3/crates/be-host-stack joining.rs, `step`).
/// Once the replica has left, the join goes and the channel opens.
#[test]
fn a_join_waits_for_this_devices_replica_of_the_block_to_leave() {
    let harness = Harness::start();
    let personal = harness.connect_personal();
    let host = Member::join(&harness, personal, "host@example.com", "Host");
    let block = Uuid::new_v4();
    create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("World"),
        None,
        false,
    );
    flush();
    drop(set_access(
        block,
        host.account(),
        be_block_graph::Access::Edit,
    ));
    flush_and_send();
    assert_eq!(status().error, None);
    let mut events = host.join_as_editor(block, true);

    open(block, CounterContent::CONTENT_TYPE);
    wait_until("the replica is in the session", |shared| {
        shared.session_hosts.get(&block) == Some(&Some(false))
    });
    want_channel(Owner::Editor(1), Some(block));
    flush();
    wait_until(
        "the join waits, and the replica stays in the session",
        |shared| {
            assert!(
                crate::joining::unjoined(shared, block),
                "the join waits while the replica is open"
            );
            assert_eq!(
                shared.session_hosts.get(&block),
                Some(&Some(false)),
                "the replica is still in the session"
            );
            true
        },
    );

    close(block);
    let (member, mut admitted) = host.admit(&mut events, block);
    wait_until("the channel is open", |shared| {
        shared.channel_hosts.get(&block) == Some(&host.account())
    });
    tell_host(block, b"here".to_vec());
    let said = host.runtime.block_on(async {
        let (from, payload) = next_hosted(&mut events, block).await;
        assert_eq!(from, member);
        admitted
            .channel
            .open(&payload)
            .expect("in order, and sealed")
    });
    assert_eq!(said, b"here");
}
