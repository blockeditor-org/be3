use be_type_text::TextBlock;

use super::*;

/// Where a change that waits is damaged, what was changed since waits behind it, also where that
/// reads: sent without it, a merge would drop what only the damaged one changed. It shows here
/// meanwhile, and goes with the damaged one as that is discarded. A move made since does not.
#[tokio::test]
async fn what_was_changed_after_a_damaged_commit_waits_behind_it() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    let folder = workspace(&laptop, "Folder").await;
    let note = note_offline(&laptop, "before", team).await;
    laptop.drain(|_| false).await.unwrap();
    drop(laptop);
    {
        let offline = harness.offline(&owner, &refs, &store);
        let mut saved = Vec::new();
        for content in ["one", "one two"] {
            let on = offline.local_head(note);
            let kept = offline.save(note, &TextBlock::of(content), on).await;
            assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");
            saved.push(offline.local_head(note).unwrap());
        }
        let to = BlockParent::Block(folder);
        offline.set_parent(note, to).await.unwrap();
        store.remove(saved[0].hash()).unwrap();
    }

    let laptop = harness.device(&owner, &refs, &store).await;
    let unread = Drained::Unread {
        block: note,
        why: be_block_content::Misread::Damaged,
    };
    assert_eq!(laptop.drain(|_| false).await.unwrap(), [unread]);
    assert_eq!(text(&owner, note).await, "before");
    assert_eq!(text(&laptop, note).await, "one two");

    assert_eq!(discard_listed(&laptop, note), [note]);
    laptop.replica_gone(note);
    let from = Some(BlockParent::Block(team));
    let moved = Drained::Moved { block: note, from };
    assert_eq!(laptop.drain(|_| false).await.unwrap(), [moved]);
    assert_eq!(laptop.pending().operations, 0);
    assert_eq!(text(&laptop, note).await, "before");
    harness.stop().await;
}
