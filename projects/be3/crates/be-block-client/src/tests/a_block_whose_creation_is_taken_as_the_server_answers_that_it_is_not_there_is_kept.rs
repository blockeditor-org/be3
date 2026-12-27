use super::*;

use be_type_text::TextContent;

/// The server is asked about a block made here before it hears of it, and takes its creation
/// before this device reads the answer: the block is there, and nothing of it is let go of.
#[tokio::test]
async fn a_block_whose_creation_is_taken_as_the_server_answers_that_it_is_not_there_is_kept() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    drop(laptop);
    let laptop = harness.offline(&owner, &refs, &store);
    let note = made_offline::<TextContent>(&laptop, "Note", team).await;
    let server = harness.url.trim_start_matches("ws://");
    let relay = be_block_fault_relay::Relay::start(server.parse().unwrap());
    reconnect_through(&relay, &laptop, &owner).await;
    assert!(laptop.creating(note));

    relay.hold_answers(true);
    let held = relay.held();
    let left = [team, note];
    let mut asking = std::pin::pin!(laptop.follow_out(&left));
    assert!(futures_util::poll!(&mut asking).is_pending());
    relay.held_beyond(held).await;
    relay.hold_answers(false);
    laptop.drain(|_| false).await.unwrap();
    assert!(!laptop.creating(note));

    let found = asking.await.unwrap();
    assert_eq!(found.len(), 1);
    assert!(!laptop.is_unsent(note));
    assert!(
        laptop
            .known_summary(note)
            .is_some_and(|note| note.access.can_edit())
    );
}
