use super::*;

use be_sdk_api::blocks::{JoinedMember, MemberEvent, MemberSaid};

/// What `block`'s host component has yet to hear, once `ready` holds of it.
fn queued_until(
    what: &str,
    block: Uuid,
    ready: impl Fn(&[MemberEvent]) -> bool,
) -> Vec<MemberEvent> {
    take_member_events_until(what, block, ready)
}

/// While this device holds a hosted block's lease, a member that speaks on its host channel is
/// admitted once the handshake and its first message check (projects/be3/guides/blocks/hosted.md, "Hosting"):
/// the host component hears it join with its account and level, and what it says, and join again
/// as it asks for the state with an empty message; what the component tells it reaches it sealed
/// on its channel; and once its grant is revoked it goes.
#[test]
fn a_member_is_admitted_hears_its_host_and_goes_when_revoked() {
    let harness = Harness::start();
    let personal = harness.connect_personal();
    let HostedPlayer {
        player,
        block,
        member,
        mut channel,
        mut events,
    } = HostedPlayer::admit(&harness, personal);
    let peer = &player.peer;

    let joined = MemberEvent::Joined(JoinedMember {
        member,
        account: player.account().into_bytes(),
        level: be_sdk_api::AccessLevel::Join,
    });
    let heard = queued_until("heard the player join", block, |events| events.len() >= 2);
    assert_eq!(
        heard,
        vec![
            joined.clone(),
            MemberEvent::Said(MemberSaid {
                member,
                payload: b"move north".to_vec(),
            }),
        ]
    );

    let asks = channel.seal(&[]);
    player
        .runtime
        .block_on(peer.connection().send_host(block, None, asks))
        .expect("the empty message goes");
    let heard = queued_until("heard it ask", block, |events| !events.is_empty());
    assert_eq!(heard, [joined], "an empty message asks for the state");

    tell_member(block, member, b"you see a door".to_vec());
    let told = player.runtime.block_on(async {
        loop {
            if let be_block_client::Event::Hosted {
                block: of, payload, ..
            } = events.recv().await.expect("the events go on")
                && of == block
            {
                break channel.open(&payload).expect("the host's message opens");
            }
        }
    });
    assert_eq!(told, b"you see a door");

    set_access(
        block,
        player.account(),
        be_block_graph::Access::None,
        |_| {},
    );
    flush_and_send();
    let heard = queued_until("heard the player go", block, |events| !events.is_empty());
    assert_eq!(heard, vec![MemberEvent::Left(member)]);
}
