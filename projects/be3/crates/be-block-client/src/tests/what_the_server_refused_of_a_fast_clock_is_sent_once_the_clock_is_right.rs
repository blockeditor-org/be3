use be_type_text::{TextBlock, TextContent};

use super::*;

const DAY: i64 = 24 * 60 * 60 * 1000;

/// A device whose clock reads eight months past the server's makes a workspace and a note in it,
/// then edits the note: the server takes the blocks and refuses their contents for their time,
/// which wait here, not set aside, as often as they are tried. Once its clock is set right one
/// drain sends all three, with no new connection, and so does one after a new connection.
#[tokio::test]
async fn what_the_server_refused_of_a_fast_clock_is_sent_once_the_clock_is_right() {
    for connects_again in [false, true] {
        let harness = Harness::start().await;
        let owner = harness.owner("owner@example.com").await;
        let refs = refs::RefsDb::memory();
        let store = MemoryStore::new();
        // Knows its organization, so it opens; its clock jumps while it is off.
        drop(harness.device(&owner, &refs, &store).await);
        let laptop = harness.offline(&owner, &refs, &store);
        laptop.set_clock_ahead(240 * DAY);
        harness.reconnect(&laptop, owner.token()).await;

        let team = laptop
            .create::<TextContent>(BlockParent::Root)
            .await
            .unwrap();
        let _ = laptop.save(team, &TextBlock::of("team"), None).await;
        let note = laptop
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        let _ = laptop.save(note, &TextBlock::of("one"), None).await;
        laptop.drain(|_| false).await.unwrap();
        let one = laptop.local_head(note).unwrap();
        let _ = laptop
            .save(note, &TextBlock::of("one two"), Some(one))
            .await;
        laptop.drain(|_| false).await.unwrap();
        let two = laptop.local_head(note).unwrap();
        assert_eq!(laptop.pending_commits(note), [one, two]);
        assert!(laptop.unsent().is_empty(), "{:?}", laptop.unsent());
        let phone = harness.second(&owner).await;
        assert_eq!(phone.remote_head(team).await.unwrap(), None);
        assert!(laptop.clock_ahead_of_server().is_some());

        laptop.set_clock_ahead(0);
        if connects_again {
            harness.reconnect(&laptop, owner.token()).await;
        }
        let drained = laptop.drain(|_| false).await.unwrap();

        assert_eq!(laptop.clock_ahead_of_server(), None);
        assert_eq!(
            laptop.pending(),
            refs::PendingCounts::default(),
            "one drain sends all of it: {drained:?}"
        );
        assert!(laptop.unsent().is_empty(), "{:?}", laptop.unsent());
        assert_eq!(text(&phone, team).await, "team");
        assert_eq!(text(&phone, note).await, "one two");
        let head = phone.remote_head(note).await.unwrap().unwrap();
        let [first] = phone.load_reached(head).await.unwrap().parents[..] else {
            panic!("the edit is not on the note's first content");
        };
        assert_eq!(laptop.resealed_as(head), [two]);
        assert_eq!(laptop.resealed_as(first), [one]);

        harness.stop().await;
    }
}
