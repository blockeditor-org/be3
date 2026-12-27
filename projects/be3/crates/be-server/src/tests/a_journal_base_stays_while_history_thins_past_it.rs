use be_block_commit::MINUTE;
use be_block_protocol::JournalBase;

use super::*;

/// The commit a block's journal rests on stays, with its objects, while later publishes that
/// seal nothing thin history past it: an ordinary seal the head moved on from, and a seal that
/// never won the head, below a seal made offline above it, held only by the merge that brought
/// them in. Once the journal moves on,
/// the old base goes as any commit does.
#[tokio::test]
async fn a_journal_base_stays_while_history_thins_past_it() {
    let harness = Harness::start().await;
    let mut phone = harness.member("phone@example.com").await;
    let account = phone.id();
    phone.organization("notes").await;
    let author = Author::new(account);
    // Half an hour ago, where the policy keeps one state per minute: every commit below lands
    // in that one minute, so each publish drops the one before it unless something holds it.
    let minute = (be_block_commit::now_milliseconds() / MINUTE - 30) * MINUTE;
    let base = |commit, sequence| {
        of_build(JournalBase {
            commit: Some(commit),
            sequence,
            state: Vec::new(),
            parts: Vec::new(),
        })
    };

    // An ordinary seal, then two publishes that seal nothing.
    let block = phone.create_block(BlockParent::Root).await;
    let first = author.compose(b"saved\n", minute, None);
    let _ = phone
        .publish(&author, block, first.0, first.1.clone(), None, minute)
        .await;
    phone.join_session(block).await;
    phone
        .submit(block, 7, 1, 0, b"an edit".to_vec())
        .await
        .unwrap();
    let sealed = author.compose(b"saved\nan edit\n", minute + 1_000, Some(first.0));
    let answered = phone
        .seal(
            &author,
            block,
            sealed.0,
            sealed.1.clone(),
            Some(first.0),
            minute + 1_000,
            Some(base(sealed.0, 1)),
        )
        .await;
    assert!(answered.is_ok(), "the seal was refused: {answered:?}");
    // An entry past the base, so readers are told of the journal.
    phone
        .submit(block, 7, 2, 1, b"another".to_vec())
        .await
        .unwrap();
    let mut head = sealed.0;
    for step in 2..4 {
        let time = minute + 1_000 * step;
        let next = author.compose(format!("draft {step}\n").as_bytes(), time, Some(head));
        let _ = phone
            .publish(&author, block, next.0, next.1, Some(head), time)
            .await;
        head = next.0;
    }
    assert_eq!(
        phone
            .journal_of(block)
            .await
            .and_then(|journal| journal.base.commit),
        Some(sealed.0)
    );
    assert!(
        history(&mut phone, block).await.contains(&sealed.0),
        "the seal the journal rests on was pruned"
    );
    assert!(
        matches!(phone.download(sealed.0.hash()).await, Ok(Some(_))),
        "the seal the journal rests on lost its commit object"
    );

    // The journal moves on: the next publish lets the old base go.
    let resealed = author.compose(b"resealed\n", minute + 5_000, Some(head));
    let _ = phone
        .seal(
            &author,
            block,
            resealed.0,
            resealed.1,
            Some(head),
            minute + 5_000,
            Some(base(resealed.0, 1)),
        )
        .await;
    let after = author.compose(b"after\n", minute + 6_000, Some(resealed.0));
    let _ = phone
        .publish(
            &author,
            block,
            after.0,
            after.1,
            Some(resealed.0),
            minute + 6_000,
        )
        .await;
    assert!(
        !history(&mut phone, block).await.contains(&sealed.0),
        "a base the journal left was kept"
    );

    // A seal that never won the head with one made offline above it, merged in, then a publish
    // past the merge.
    let block = phone.create_block(BlockParent::Root).await;
    let first = author.compose(b"saved\n", minute, None);
    let _ = phone
        .publish(&author, block, first.0, first.1.clone(), None, minute)
        .await;
    phone.join_session(block).await;
    phone
        .submit(block, 7, 1, 0, b"an edit".to_vec())
        .await
        .unwrap();
    let sealed = author.compose(b"saved\nan edit\n", minute + 1_000, Some(first.0));
    let renamed = author.compose(b"saved\n", minute + 1_000, Some(first.0));
    let _ = phone
        .publish(
            &author,
            block,
            renamed.0,
            renamed.1.clone(),
            Some(first.0),
            minute + 1_000,
        )
        .await;
    let above = author.compose(b"saved\nan edit\nmore\n", minute + 1_500, Some(sealed.0));
    let merged = author.compose(b"saved\nan edit\nmore\n", minute + 2_000, Some(renamed.0));
    let mut held = merged.1.clone();
    held.extend(author.objects_of(above.0, &above.1));
    held.extend(author.objects_of(sealed.0, &sealed.1));
    let mut uploaded = author.objects_of(merged.0, &merged.1);
    uploaded.extend(held.iter().copied());
    phone.upload(&author.store, &uploaded).await;
    let before = author.held_by(Some(renamed.0));
    let journal = base(sealed.0, 1);
    let answered = phone
        .call(move |peer| {
            peer.write::<be_block_protocol::PublishOutcome>(Op::Publish {
                block,
                expected: Some(renamed.0),
                commit: Some(be_block_protocol::NewCommit {
                    id: merged.0,
                    parents: vec![renamed.0, above.0],
                    held: objects_change(&before, held),
                    whole: false,
                    time: minute + 2_000,
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: Some(journal),
            })
        })
        .await;
    assert!(answered.is_ok(), "the merge was refused: {answered:?}");
    phone
        .submit(block, 7, 2, 1, b"another".to_vec())
        .await
        .unwrap();
    let past = author.compose(b"past the merge\n", minute + 3_000, Some(merged.0));
    let _ = phone
        .publish(
            &author,
            block,
            past.0,
            past.1,
            Some(merged.0),
            minute + 3_000,
        )
        .await;
    assert_eq!(
        phone
            .journal_of(block)
            .await
            .and_then(|journal| journal.base.commit),
        Some(sealed.0)
    );
    assert!(
        matches!(phone.download(sealed.0.hash()).await, Ok(Some(_))),
        "the merged seal the journal rests on lost its commit object"
    );
    for chunk in &sealed.1 {
        assert!(
            matches!(phone.download(*chunk).await, Ok(Some(_))),
            "the merged seal the journal rests on lost an object"
        );
    }

    harness.stop().await;
}

async fn history(client: &mut TestClient, block: Uuid) -> Vec<CommitId> {
    client
        .history(block)
        .await
        .into_iter()
        .map(|entry| entry.commit)
        .collect()
}
