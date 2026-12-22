use super::*;

use be_sdk_api::blocks::ChannelEvent;

/// A Join editor's empty message, sent as another editor of its block comes here, reaches the
/// block's host on the channel already open, which stays open.
#[test]
fn an_empty_message_reaches_the_host_on_the_open_channel() {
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
    let (member, mut admitted) = admit(&host, &mut events, block);
    let open = ChannelEvent::Open(host.account().into_bytes());
    let heard = channel_until("heard it open", block, |count| count >= 1);
    assert_eq!(heard, [open]);

    tell_host(block, Vec::new());
    let (from, asked) = host.runtime.block_on(next_hosted(&mut events, block));
    assert_eq!(from, member);
    let asked = admitted.channel.open(&asked).expect("the same channel");
    assert!(asked.is_empty());
    let sealed = admitted.channel.seal(b"state");
    host.runtime
        .block_on(
            host.peer
                .connection()
                .send_host(block, Some(member), sealed),
        )
        .expect("the host's message goes");
    let heard = channel_until("heard the state", block, |count| count >= 1);
    assert_eq!(heard, [ChannelEvent::Said(b"state".to_vec())]);
}
