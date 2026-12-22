use super::*;

use be_sdk_api::blocks::ChannelEvent;

/// A channel asked for again, for an editor that lost what was said on it, closes for every
/// editor here that joins it, and opens once the host admitted this device again.
#[test]
fn a_channel_joined_again_closes_and_its_host_greets_the_member_anew() {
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
    set_access(block, host.account(), be_block_graph::Access::Edit, |_| {});
    flush_and_send();
    assert_eq!(status().error, None);

    let mut events = join_as_editor(&host, block, true);
    want_channel(Owner::Editor(1), Some(block));
    let (member, _) = admit(&host, &mut events, block);
    let open = ChannelEvent::Open(host.account().into_bytes());
    let heard = channel_until("heard it open", block, |count| count >= 1);
    assert_eq!(heard, [open.clone()]);

    rejoin_channel(block);
    let (again, mut admitted) = admit(&host, &mut events, block);
    assert_eq!(again, member, "the same device");
    let sealed = admitted.channel.seal(b"state");
    host.runtime
        .block_on(
            host.peer
                .connection()
                .send_host(block, Some(member), sealed),
        )
        .expect("the host's message goes");
    let heard = channel_until("heard it open again", block, |count| count >= 3);
    assert_eq!(
        heard,
        [
            ChannelEvent::Closed,
            open,
            ChannelEvent::Said(b"state".to_vec())
        ]
    );
}
