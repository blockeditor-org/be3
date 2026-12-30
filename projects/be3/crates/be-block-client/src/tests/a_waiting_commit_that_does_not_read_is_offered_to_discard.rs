use be_block_content::Misread;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// What a change holds may be damaged or gone though the operation that waits to send it reads. It
/// is told as one that never goes, and listed to discard, whether the server has the block or this
/// device made it: discarded, the block is as the server has it and is edited on. One whose commit
/// the server took, the answer lost, is read from there instead.
#[tokio::test]
async fn a_waiting_commit_that_does_not_read_is_offered_to_discard() {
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
    let taken = {
        let offline = harness.offline(&owner, &file.open(), &store);
        let taken = note_offline(&offline, "taken", team).await;
        offline.write_waiting().unwrap();
        taken
    };
    {
        // Sends it from what the device had kept by then, so the device hears no answer.
        let answered = RefsFile::new();
        std::fs::copy(&file.0, &answered.0).unwrap();
        let sent = harness.device(&owner, &answered.open(), &store).await;
        sent.drain(|_| false).await.unwrap();
    }
    let (commit_gone, part_gone) = {
        let offline = harness.offline(&owner, &file.open(), &store);
        let on = offline.local_head(note);
        let away = TextBlock::of("away");
        offline.save(note, &away, on).await.unwrap();
        let commit_gone = note_offline(&offline, "commit gone", team).await;
        let part_gone = note_offline(&offline, "part gone", team).await;
        offline.write_waiting().unwrap();
        (commit_gone, part_gone)
    };
    let store = {
        let offline = harness.offline(&owner, &file.open(), &store);
        let head = |block| offline.local_head(block).unwrap();
        let loaded = offline.load_head(part_gone, head(part_gone)).await;
        let part = loaded.unwrap().manifest.root.expect("it has content");
        for gone in [head(commit_gone).hash(), part.hash(), head(taken).hash()] {
            store.remove(gone).unwrap();
        }
        Damaged::of(store.clone(), [head(note).hash()])
    };

    let laptop = harness.device(&owner, &file.open(), &store).await;
    let damaged = [note, commit_gone, part_gone];
    // The first reads the commit the server took, and makes the blocks.
    laptop.drain(|_| false).await.unwrap();
    let mut told = laptop.drain(|_| false).await.unwrap();
    told.retain(|outcome| !matches!(outcome, Drained::Published { block, .. } if *block == taken));
    let unread = |block| Drained::Unread {
        block,
        why: Misread::Damaged,
    };
    assert_eq!(told, damaged.map(unread));
    let listed: std::collections::HashSet<Uuid> = (laptop.unsent().into_iter())
        .map(|unsent| {
            assert_eq!(unsent.refused, Some(crate::Unsendable::Damaged));
            unsent.block
        })
        .collect();
    assert_eq!(listed, damaged.into());

    for block in damaged {
        assert_eq!(discard_listed(&laptop, block), [block]);
        laptop.replica_gone(block);
    }
    assert!(laptop.unsent().is_empty());
    assert_eq!(laptop.pending().operations, 0);
    assert_eq!(text(&laptop, note).await, "before");
    for block in damaged {
        let after = TextBlock::of("after");
        let on = laptop.remote_head(block).await.unwrap();
        let saved = laptop.save(block, &after, on).await;
        assert!(matches!(saved, Ok(Saved::Published(_))), "{saved:?}");
        assert_eq!(text(&owner, block).await, "after");
    }
    assert_eq!(text(&owner, taken).await, "taken");
    let kind = laptop
        .known_summary(commit_gone)
        .map(|note| note.content_type);
    assert_eq!(kind, Some(TextContent::CONTENT_TYPE));
    harness.stop().await;
}
