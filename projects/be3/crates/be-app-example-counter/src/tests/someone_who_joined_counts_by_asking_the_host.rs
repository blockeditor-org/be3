use be_sdk_beui::{BlockCommand, ChannelEvent, JoinedMember, MemberEvent, MemberSaid};

use super::*;
use crate::root::CounterHost;

/// One end of the counter's host channel and the other: the host tells who joins the count, and
/// again as it adds the one they ask for.
#[test]
fn someone_who_joined_counts_by_asking_the_host() {
    let block = Uuid::new_v4();
    let mut host = BeuiTest::<CounterHost>::hosting(block);
    host.store()
        .register(be_type_example_counter::registrations());
    host.hold(None, CounterContent::default());
    host.run();
    let mut joined = BeuiTest::<CounterRoot>::joined(block);
    joined.run();
    let shown = |joined: &mut BeuiTest<CounterRoot>| {
        let told = joined.document().find_test_id("counter.told");
        let told = told.expect("they are shown the count");
        joined.document().node_detail(told).expect("it is text")
    };
    let waiting = "\"Waiting for someone to host the counter.\"";
    assert_eq!(shown(&mut joined), waiting);

    let account = Uuid::new_v4();
    let level = be_sdk_beui::AccessLevel::Join;
    host.hear_member(MemberEvent::Joined(JoinedMember {
        member: 1,
        account,
        level,
    }));
    joined.hear_channel(ChannelEvent::Open(account));
    let tells = |host: &mut BeuiTest<CounterHost>, joined: &mut BeuiTest<CounterRoot>| {
        for (_, command) in host.take_block_commands() {
            if let BlockCommand::TellMember(MemberSaid { member: 1, payload }) = command {
                joined.hear_channel(ChannelEvent::Said(payload));
            }
        }
    };
    tells(&mut host, &mut joined);
    assert_eq!(shown(&mut joined), "\"1\"", "the one the host itself adds");

    joined.click("counter.ask");
    for (_, command) in joined.take_block_commands() {
        if let BlockCommand::TellHost(payload) = command {
            host.hear_member(MemberEvent::Said(MemberSaid { member: 1, payload }));
        }
    }
    tells(&mut host, &mut joined);
    assert_eq!(shown(&mut joined), "\"2\"");
    assert_eq!(host.content::<CounterContent>(None).root().value(), 2);

    joined.hear_channel(ChannelEvent::Closed);
    assert_eq!(shown(&mut joined), waiting, "the host left");
}
