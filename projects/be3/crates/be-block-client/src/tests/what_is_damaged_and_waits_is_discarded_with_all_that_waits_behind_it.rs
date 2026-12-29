use be_block_content::Misread;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// A change that waits and is damaged keeps what was made of its block since from being sent for
/// good, and one that makes its block what was made in that too, online as well. All of it is shown
/// as it is until the person discards it: a block the server has is then as the server has it, and
/// may be edited on, and one it never had is gone, and may be made again.
#[tokio::test]
async fn what_is_damaged_and_waits_is_discarded_with_all_that_waits_behind_it() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let (team, note) = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        let note = note_offline(&laptop, "before", team).await;
        laptop.drain(|_| false).await.unwrap();
        (team, note)
    };
    let write = async |peer: &Peer<MemoryStore>, said: &str| {
        let on = peer.local_head(note);
        peer.save(note, &TextBlock::of(said), on).await.unwrap();
    };
    let (made, inside) = {
        let offline = harness.offline(&owner, &file.open(), &store);
        write(&offline, "away").await;
        let made = note_offline(&offline, "made away", team).await;
        let inside = note_offline(&offline, "in it", made).await;
        offline.write_waiting().unwrap();
        (made, inside)
    };
    file.damage_waiting(note, 0);
    file.damage_waiting(made, 0);

    {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let later = laptop
            .create::<TextContent>(BlockParent::Block(made))
            .await
            .expect("it is made on the device, and waits as what it is in does");
        write(&laptop, "away, and since").await;
        let unread = |block| Drained::Unread {
            block,
            why: Misread::Damaged,
        };
        let drained = laptop.drain(|_| false).await.unwrap();
        assert_eq!(drained, [unread(note), unread(made)]);
        assert_eq!(text(&laptop, note).await, "away, and since");

        let mut listed: Vec<_> = (laptop.unsent().into_iter())
            .map(|unsent| {
                assert_eq!(unsent.refused, Some(crate::Unsendable::Damaged));
                (unsent.block, unsent.unmade, unsent.made_in)
            })
            .collect();
        listed.sort();
        let mut expected = [
            (note, false, None),
            (made, true, None),
            (inside, true, Some(made)),
            (later, true, Some(made)),
        ];
        expected.sort();
        assert_eq!(listed, expected);

        let mut discarded = laptop.discard_unsent(made).unwrap();
        discarded.sort();
        let mut expected = [made, inside, later];
        expected.sort();
        assert_eq!(discarded, expected);
        assert_eq!(laptop.discard_unsent(note).unwrap(), [note]);
        assert!(laptop.unsent().is_empty());
        assert_eq!(laptop.pending().operations, 0);
        assert_eq!(text(&laptop, note).await, "before");
        assert!(
            laptop.discarded(note),
            "nothing of it is kept while a replica may hold what is gone"
        );
        laptop.may_edit_again(note).unwrap();
        laptop.write_waiting().unwrap();
    }

    let laptop = harness.device(&owner, &file.open(), &store).await;
    assert!(!laptop.keys().holds_log(made), "it is no block's log");
    laptop
        .create_block(
            made,
            TextContent::CONTENT_TYPE,
            BlockParent::Block(team),
            &be_block_content::BlockMetadata::named("made again"),
            false,
        )
        .await
        .expect("the block is made under its id again");
    write(&laptop, "after").await;
    laptop.drain(|_| false).await.unwrap();
    assert_eq!(text(&owner, note).await, "after");

    harness.stop().await;
}
