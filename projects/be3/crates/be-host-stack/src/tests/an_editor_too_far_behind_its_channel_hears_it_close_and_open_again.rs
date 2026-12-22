use super::*;

use be_sdk_api::blocks::ChannelEvent;

/// A Join editor that takes nothing of what its host says loses the channel once a full queue waits
/// for it, not a message in the middle: it hears every one said until then in order, that the
/// channel closed, and, having taken those, the channel open again.
#[test]
fn an_editor_too_far_behind_its_channel_hears_it_close_and_open_again() {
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
    // A few at a time, so the connection to this device never lags behind the host's.
    let mut said = 0u32;
    let closed = |said: u32| {
        crate::wait_until("this device heard what the host said", |shared| {
            let closed = !shared.channel_hosts.contains_key(&block);
            (closed || shared.channel_news.len(block) > said as usize).then_some(closed)
        })
    };
    wait_until("the channel is open", |shared| {
        shared.channel_hosts.contains_key(&block)
    });
    while !closed(said) {
        host.runtime.block_on(async {
            for _ in 0..64 {
                let sealed = admitted.channel.seal(&said.to_le_bytes());
                host.peer
                    .connection()
                    .send_host(block, Some(member), sealed)
                    .await
                    .expect("the host's message goes");
                said += 1;
            }
        });
    }
    wait_until("it waits for its editor before it joins again", |shared| {
        crate::joining::unjoined(shared, block)
    });

    let heard = channel_until("heard all that waited", block, |count| {
        count > said as usize - 64
    });
    let last = heard.len() as u32 - 2;
    let expected: Vec<ChannelEvent> = std::iter::once(open.clone())
        .chain((0..last).map(|at| ChannelEvent::Said(at.to_le_bytes().to_vec())))
        .chain([ChannelEvent::Closed])
        .collect();
    assert!(heard == expected, "{} events, in order", heard.len());

    admit(&host, &mut events, block);
    let heard = channel_until("heard it open again", block, |count| count >= 1);
    assert_eq!(heard, [open]);
}
