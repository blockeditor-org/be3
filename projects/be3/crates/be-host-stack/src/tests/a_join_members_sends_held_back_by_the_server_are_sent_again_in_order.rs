use super::*;

use crate::testing::next_hosted;

/// A Join member that tells its host more than the server lets one account send at once (its burst,
/// here a few, then `HOST_MESSAGES_PER_SECOND`) has its sends held back (`ErrorCode::SlowDown`):
/// each is sent again, the same bytes, before any after it, so the host hears every one, in order,
/// on a channel that never breaks (projects/be3/crates/be-host-stack joining.rs).
#[test]
fn a_join_members_sends_held_back_by_the_server_are_sent_again_in_order() {
    // The handshake and the channel's first message take two of the burst.
    let harness = Harness::holding_host_messages_after(4.0);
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
    want_channel(Owner::Editor(1), Some(block));
    let (member, mut admitted) = host.admit(&mut events, block);
    wait_until("the channel is open", |shared| {
        shared.channel_hosts.get(&block) == Some(&host.account())
    });

    // Past the burst, so the server holds some back however fast they are sent.
    let told: Vec<Vec<u8>> = (0..12u32).map(|at| at.to_le_bytes().to_vec()).collect();
    for payload in &told {
        tell_host(block, payload.clone());
    }
    let heard = host.runtime.block_on(async {
        let mut heard = Vec::new();
        while heard.len() < told.len() {
            let (from, payload) = next_hosted(&mut events, block).await;
            assert_eq!(from, member);
            heard.push(
                admitted
                    .channel
                    .open(&payload)
                    .expect("in order, and sealed"),
            );
        }
        heard
    });
    assert_eq!(heard, told, "every message arrives once, in order");
    wait_until("the server held some back", |shared| {
        crate::joining::slowed(shared) > 0
    });
}
