use super::*;

use be_sdk_api::blocks::MemberEvent;

/// A member asking for the state over and over, with empty messages the host component has yet to
/// hear of, is held to as many as one that says something is: then its channel goes, and what the
/// device keeps for the component grows no further.
#[test]
fn a_member_that_asks_faster_than_its_host_reads_is_dropped() {
    let harness = Harness::holding_host_messages_after(EVENTS_KEPT as f64 + 16.0);
    let personal = harness.connect_personal();
    let HostedPlayer {
        player,
        block,
        member,
        mut channel,
        ..
    } = HostedPlayer::admit(&harness, personal);
    take_member_events_until("heard the player join", block, |events| events.len() >= 2);

    player.runtime.block_on(async {
        for _ in 0..=EVENTS_KEPT {
            player
                .peer
                .connection()
                .send_host(block, None, channel.seal(&[]))
                .await
                .expect("the empty message goes");
        }
    });
    let heard = take_member_events_until("dropped the player", block, |events| {
        events.len() > EVENTS_KEPT
    });
    let (last, asked) = heard.split_last().expect("it heard something");
    assert_eq!(*last, MemberEvent::Left(member));
    assert_eq!(asked.len(), EVENTS_KEPT);
    assert!(
        asked
            .iter()
            .all(|event| matches!(event, MemberEvent::Joined(_)))
    );
}
