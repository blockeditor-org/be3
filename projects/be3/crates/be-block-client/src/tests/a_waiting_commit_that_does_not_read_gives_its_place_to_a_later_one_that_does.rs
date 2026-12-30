use be_type_text::TextBlock;

use super::*;

/// Each change holds all of the content, so where one that waits is damaged and a later one reads,
/// that is sent on what the damaged one went on, and nothing is offered to discard. Where none
/// reads, what was made since waits behind the damaged one, and a move is not discarded with it. A
/// change made after the damage was found takes its place too.
#[tokio::test]
async fn a_waiting_commit_that_does_not_read_gives_its_place_to_a_later_one_that_does() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let (team, folder, passed, stays, typed) = {
        let laptop = harness.device(&owner, &refs, &store).await;
        let team = workspace(&laptop, "Team").await;
        let folder = workspace(&laptop, "Folder").await;
        let passed = note_offline(&laptop, "before", team).await;
        let stays = note_offline(&laptop, "before", team).await;
        let typed = note_offline(&laptop, "before", team).await;
        laptop.drain(|_| false).await.unwrap();
        (team, folder, passed, stays, typed)
    };
    let base = owner.remote_head(passed).await.unwrap().unwrap();
    let last = {
        let offline = harness.offline(&owner, &refs, &store);
        let mut saved = Vec::new();
        for (note, content) in [
            (passed, "one"),
            (passed, "one two"),
            (passed, "one two three"),
            (passed, "one two three four"),
            (stays, "one"),
            (stays, "one two"),
            (typed, "one"),
        ] {
            let on = offline.local_head(note);
            let kept = offline.save(note, &TextBlock::of(content), on).await;
            assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");
            saved.push(offline.local_head(note).unwrap());
        }
        for note in [passed, stays] {
            let to = BlockParent::Block(folder);
            offline.set_parent(note, to).await.unwrap();
        }
        for damaged in [0, 1, 4, 5, 6] {
            store.remove(saved[damaged].hash()).unwrap();
        }
        saved[3]
    };

    let laptop = harness.device(&owner, &refs, &store).await;
    let told = laptop.drain(|_| false).await.unwrap();
    let head = owner.remote_head(passed).await.unwrap().unwrap();
    let block = passed;
    let unread = |block| Drained::Unread {
        block,
        why: be_block_content::Misread::Damaged,
    };
    let from = Some(BlockParent::Block(team));
    assert_eq!(
        told,
        [
            Drained::Resealed { block },
            Drained::Published { block, head },
            unread(stays),
            unread(typed),
            Drained::Moved { block, from },
        ]
    );
    assert_eq!(text(&owner, passed).await, "one two three four");
    let sent = owner.load_head(passed, head).await.unwrap();
    let first = laptop.load_reached(sent.parents[0]).await.unwrap();
    assert_eq!(first.parents, [base], "it goes on what the damaged one did");
    assert!(laptop.resealed_as(head).contains(&last));

    let listed = || -> std::collections::HashSet<Uuid> {
        let unsent = laptop.unsent().into_iter();
        unsent.map(|unsent| unsent.block).collect()
    };
    assert_eq!(listed(), [stays, typed].into());
    let on = laptop.local_head(typed);
    let content = laptop
        .write_content(
            typed,
            be_type_text::TextContent::CONTENT_TYPE,
            TextBlock::of("one two").parts(),
        )
        .await
        .unwrap();
    let sealed = laptop.seal(typed, Write::written(content, on)).await;
    assert!(matches!(sealed, Ok(Sealed::Sealed(_))), "{sealed:?}");
    assert_eq!(listed(), [stays].into(), "a discard would take what reads");
    assert_eq!(discard_listed(&laptop, stays), [stays]);
    let told = laptop.drain(|_| false).await.unwrap();
    assert!(told.contains(&Drained::Moved { block: stays, from }));
    assert_eq!(laptop.pending().operations, 0);
    assert_eq!(text(&owner, typed).await, "one two");
    assert_eq!(text(&owner, stays).await, "before");
    harness.stop().await;
}
