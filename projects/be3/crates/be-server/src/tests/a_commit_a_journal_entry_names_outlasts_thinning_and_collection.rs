use be_block_commit::MINUTE;

use super::*;

/// A replacement's stash is in no history: the block holds its objects until a commit takes
/// them. While the journal holds the entry that names it, they stay past the hold's grace, and
/// past a publish that holds some of the same objects and is thinned away again.
#[tokio::test]
async fn a_commit_a_journal_entry_names_outlasts_thinning_and_collection() {
    let harness = Harness::start().await;
    let mut phone = harness.member("phone@example.com").await;
    let account = phone.id();
    phone.organization("notes").await;
    let author = Author::new(account);
    // Half an hour ago, where the policy keeps one state per minute.
    let minute = (be_block_commit::now_milliseconds() / MINUTE - 30) * MINUTE;
    let block = phone.create_block(BlockParent::Root).await;
    let first = author.compose(b"saved\n", minute, None);
    let _ = phone
        .publish(&author, block, first.0, first.1.clone(), None, minute)
        .await;
    phone.join_session(block).await;

    let stash = author.compose(b"an old version\n", minute + 500, Some(first.0));
    let objects = author.objects_of(stash.0, &stash.1);
    phone.upload(&author.store, &objects).await;
    let held = objects.clone();
    phone
        .call(move |peer| {
            peer.write::<()>(be_block_protocol::Op::HoldObjects {
                block,
                objects: held,
                hold: Hold::UntilCommitted,
            })
        })
        .await
        .unwrap();
    phone
        .submit(block, 7, 1, 0, b"a replacement by the stash".to_vec())
        .await
        .unwrap();

    // One with the stash's bytes, then two that let it go, all in one minute.
    let mut head = first.0;
    for (step, text) in [(1, "an old version\n"), (2, "a draft\n"), (3, "another\n")] {
        let time = minute + 1_000 * step;
        let next = author.compose(text.as_bytes(), time, Some(head));
        let published = phone
            .publish(&author, block, next.0, next.1, Some(head), time)
            .await;
        assert!(published.is_ok(), "{published:?}");
        head = next.0;
    }
    let kept = phone.history(block).await;
    assert_eq!(
        kept.iter().map(|entry| entry.commit).collect::<Vec<_>>(),
        [head, first.0],
        "the drafts were thinned, and the journal's base was not"
    );

    let impatient = ServerStore::open_with(
        &harness.directory,
        crate::store::StorageLimits {
            upload_grace: Duration::ZERO,
            ..crate::store::StorageLimits::DEFAULT
        },
        None,
        crate::outside::Outside::SYSTEM,
    )
    .unwrap();
    impatient.collect_uploads().await.unwrap();
    for object in &objects {
        assert!(
            impatient.objects().has(*object).unwrap(),
            "the stash the journal names lost an object"
        );
    }
    drop(impatient);
    harness.stop().await;
}
