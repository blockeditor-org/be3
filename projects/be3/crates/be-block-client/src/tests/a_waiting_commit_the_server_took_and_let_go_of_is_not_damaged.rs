use be_block_store::FileStore;
use be_type_text::TextBlock;

use super::*;

/// The server took a change whose answer never arrived, another device wrote over it, and the
/// server let go of it since. Gone from this device too, it is settled, as what it said is in the
/// server's head: called damaged, a discard would take what was made since.
#[tokio::test]
async fn a_waiting_commit_the_server_took_and_let_go_of_is_not_damaged() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let note = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        let note = note_offline(&laptop, "before", team).await;
        laptop.drain(|_| false).await.unwrap();
        note
    };
    let taken = {
        let offline = harness.offline(&owner, &file.open(), &store);
        let on = offline.local_head(note);
        let kept = offline.save(note, &TextBlock::of("taken"), on).await;
        assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");
        offline.write_waiting().unwrap();
        offline.local_head(note).unwrap()
    };
    {
        // Sends it from what the device had kept by then, so the device hears no answer.
        let answered = RefsFile::new();
        std::fs::copy(&file.0, &answered.0).unwrap();
        let sent = harness.device(&owner, &answered.open(), &store).await;
        sent.drain(|_| false).await.unwrap();
    }
    let over = TextBlock::of("taken, and written over");
    let saved = owner.save(note, &over, Some(taken)).await.unwrap();
    let head = saved.published().unwrap();
    store.remove(taken.hash()).unwrap();
    // The server keeps the head replaced if it was the last of its minute.
    let objects = FileStore::open(harness.server.directory.join("objects")).unwrap();
    objects.remove(taken.hash()).unwrap();

    let laptop = harness.device(&owner, &file.open(), &store).await;
    assert_eq!(
        laptop.drain(|_| false).await.unwrap(),
        [Drained::Published { block: note, head }]
    );
    assert!(laptop.unsent().is_empty());
    assert_eq!(laptop.pending().operations, 0);
    assert_eq!(text(&laptop, note).await, "taken, and written over");
    harness.stop().await;
}
