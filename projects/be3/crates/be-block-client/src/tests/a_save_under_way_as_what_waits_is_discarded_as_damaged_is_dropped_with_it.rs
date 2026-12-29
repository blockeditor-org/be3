use std::sync::Arc;

use be_type_text::{TextBlock, TextContent};

use super::*;

/// A save under way as the person discards what waits of its block, damaged, goes on what is let go
/// of: it is dropped with that though it ends after, and even once the block is edited on.
#[tokio::test]
async fn a_save_under_way_as_what_waits_is_discarded_as_damaged_is_dropped_with_it() {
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
    {
        let offline = harness.offline(&owner, &file.open(), &store);
        let on = offline.local_head(note);
        let saved = offline.save(note, &TextBlock::of("away"), on).await;
        saved.unwrap();
        offline.write_waiting().unwrap();
    }
    file.damage_waiting(note, 0);

    let laptop = harness.device(&owner, &file.open(), &store).await;
    laptop.drain(|_| false).await.unwrap();
    let paused = Arc::new(tokio::sync::Notify::new());
    let resume = Arc::new(tokio::sync::Notify::new());
    laptop.pause_before_queue(paused.clone(), resume.clone());
    let encoded = TextBlock::of("away, and since").encode();
    let on = laptop.local_head(note);
    let (sealed, ()) = tokio::join!(
        laptop.seal(
            note,
            Write::encoded(TextContent::CONTENT_TYPE, &encoded, on)
        ),
        async {
            paused.notified().await;
            assert_eq!(discard_listed(&laptop, note), [note]);
            // A join on its way lets nothing in while the replica that holds it is still open.
            let joined = laptop.join_session(note, BUILD).await;
            joined.unwrap();
            assert!(laptop.discarded(note));
            laptop.replica_gone(note);
            resume.notify_one();
        }
    );
    assert!(
        matches!(sealed, Err(ClientError::Discarded(_))),
        "{sealed:?}"
    );
    assert!(laptop.pending_commits(note).is_empty());
    assert_eq!(text(&laptop, note).await, "before");

    let on = laptop.local_head(note);
    let saved = laptop.save(note, &TextBlock::of("after"), on).await;
    saved.unwrap();
    laptop.drain(|_| false).await.unwrap();
    assert_eq!(text(&owner, note).await, "after");
    harness.stop().await;
}
