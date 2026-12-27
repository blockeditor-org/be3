use be_block_protocol::JournalBase;

use super::*;

/// A sealing publish's journal base names the commit published, or, for a merge of seals that
/// never won the head (`Write::trims_journal_to`), a seal it holds: the parent the merge brings
/// in, or one below it with seals made offline above it, uploaded with the merge. Refused: a
/// base the publish does not hold, the head the merge goes on, the parent of a commit that
/// merges nothing or content it holds, and a trim with no new commit resting on anything but
/// the head. Taken: the merged seal below the parent, which the journal then rests on, and every
/// participant is told it does: a holder that had not sealed those entries yet would otherwise
/// count them again over the merge. The merge itself is not told as a seal, since a participant
/// that took it so would leave out what it merged.
#[tokio::test]
async fn a_journal_base_off_the_commit_published_is_only_a_merged_seal_the_block_holds() {
    let harness = Harness::start().await;
    let mut phone = harness.member("phone@example.com").await;
    let account = phone.id();
    phone.organization("notes").await;
    let block = phone.create_block(BlockParent::Root).await;
    let author = Author::new(account);
    let first = author.compose(b"saved\n", 1_000, None);
    let _ = phone
        .publish(&author, block, first.0, first.1.clone(), None, 1_000)
        .await;
    phone.join_session(block).await;
    phone
        .submit(block, 7, 1, 0, b"an edit".to_vec())
        .await
        .unwrap();
    // A seal of the edit that never won the head: a rename went first.
    let sealed = author.compose(b"saved\nan edit\n", 2_000, Some(first.0));
    let renamed = author.compose(b"saved\n", 2_000, Some(first.0));
    let _ = phone
        .publish(
            &author,
            block,
            renamed.0,
            renamed.1.clone(),
            Some(first.0),
            2_000,
        )
        .await;
    let base = |commit| {
        of_build(JournalBase {
            commit: Some(commit),
            sequence: 1,
            state: Vec::new(),
            parts: Vec::new(),
        })
    };
    // A seal made offline above the seal, which the merge brings in.
    let above = author.compose(b"saved\nan edit\nmore\n", 2_200, Some(sealed.0));
    let merged = author.compose(b"saved\nan edit\nmore\n", 3_000, Some(renamed.0));
    let never_sent = author.compose(b"never sent\n", 2_500, Some(first.0));
    let refused = |answered: Result<be_block_protocol::PublishOutcome, Error>, what: &str| {
        assert!(
            matches!(&answered, Err(error) if error.code == ErrorCode::InvalidRequest),
            "{what} was taken: {answered:?}"
        );
    };

    // A parent the block never got.
    let answered = merge(
        &mut phone,
        &author,
        block,
        (merged.0, &merged.1),
        renamed.0,
        never_sent.0,
        Vec::new(),
        base(never_sent.0),
    )
    .await;
    refused(answered, "a base the block does not hold");
    // The head the merge goes on.
    let answered = merge(
        &mut phone,
        &author,
        block,
        (merged.0, &merged.1),
        renamed.0,
        above.0,
        author.objects_of(above.0, &above.1),
        base(renamed.0),
    )
    .await;
    refused(answered, "a base on the head the merge goes on");
    // A commit that merges nothing.
    let answered = phone
        .seal(
            &author,
            block,
            merged.0,
            merged.1.clone(),
            Some(renamed.0),
            3_000,
            Some(base(renamed.0)),
        )
        .await;
    refused(
        answered,
        "a base on the parent of a commit that merges nothing",
    );
    // A commit that merges nothing, naming content it holds: no commit, and only a merge holds
    // another.
    let answered = phone
        .seal(
            &author,
            block,
            merged.0,
            merged.1.clone(),
            Some(renamed.0),
            3_000,
            Some(base(CommitId::from_hash(merged.1[0]))),
        )
        .await;
    refused(
        answered,
        "a base on content held by a commit that merges nothing",
    );
    // A trim with no new commit, resting on another commit.
    let answered = phone
        .trim(&author, block, renamed.clone(), base(first.0))
        .await;
    refused(answered, "a trim with no new commit resting off the head");
    // A seal below the parent that the merge does not hold, though the block will.
    let answered = merge(
        &mut phone,
        &author,
        block,
        (merged.0, &merged.1),
        renamed.0,
        above.0,
        author.objects_of(above.0, &above.1),
        base(sealed.0),
    )
    .await;
    refused(answered, "a base below the parent the merge does not hold");

    let mut held = author.objects_of(above.0, &above.1);
    held.extend(author.objects_of(sealed.0, &sealed.1));
    let answered = merge(
        &mut phone,
        &author,
        block,
        (merged.0, &merged.1),
        renamed.0,
        above.0,
        held,
        base(sealed.0),
    )
    .await;
    assert_eq!(
        answered.map(|outcome| matches!(outcome, be_block_protocol::PublishOutcome::Published(..))),
        Ok(true),
        "the merge over the seal was refused"
    );
    // The journal is read with an entry in it.
    phone
        .submit(block, 7, 2, 1, b"another".to_vec())
        .await
        .unwrap();
    let mut told = Vec::new();
    loop {
        match phone.notification().await {
            Notice::Sealed {
                commit,
                through,
                on,
                state,
                ..
            } => told.push((commit, through, on, state.is_some())),
            Notice::Sequenced { entry, .. } if entry.counter == 2 => break,
            _ => {}
        }
    }
    assert_eq!(told, [(sealed.0, 1, Some(sealed.0), true)]);
    let journal = phone
        .journal_of(block)
        .await
        .expect("the block has a journal");
    assert_eq!(
        (
            journal.base.commit,
            journal.base.sequence,
            journal
                .entries
                .iter()
                .map(|entry| entry.sequence)
                .collect::<Vec<_>>()
        ),
        (Some(sealed.0), 1, vec![2]),
        "the journal rests on the merged seal, past the edit it holds"
    );
}

/// Publishes `commit` as a merge of `ours` onto `theirs`, the head, holding and uploading
/// `brought` besides its own objects, trimming the journal with `journal`.
#[allow(clippy::too_many_arguments)]
async fn merge(
    phone: &mut TestClient,
    author: &Author,
    block: Uuid,
    (commit, chunks): (CommitId, &[Hash]),
    theirs: CommitId,
    ours: CommitId,
    brought: Vec<Hash>,
    journal: be_block_protocol::JournalSeal,
) -> Result<be_block_protocol::PublishOutcome, Error> {
    let mut held = chunks.to_vec();
    held.extend(brought);
    let mut uploaded = author.objects_of(commit, chunks);
    uploaded.extend(held.iter().copied());
    phone.upload(&author.store, &uploaded).await;
    let before = author.held_by(Some(theirs));
    phone
        .call(move |peer| {
            peer.write::<be_block_protocol::PublishOutcome>(Op::Publish {
                block,
                expected: Some(theirs),
                commit: Some(be_block_protocol::NewCommit {
                    id: commit,
                    parents: vec![theirs, ours],
                    held: objects_change(&before, held),
                    whole: false,
                    time: 3_000,
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: Some(journal),
            })
        })
        .await
}
