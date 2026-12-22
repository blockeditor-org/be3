use be_block_commit::Run;
use be_block_protocol::{JournalBase, JournalSeal, PublishOutcome};

use super::*;

/// A holder starts the order over under a new name without entries its own build numbered, as when
/// a commit they need is gone or a part of them does not read: they are dropped, and every reader
/// is told so. A seal of the order before then lands without trimming the new one.
#[tokio::test]
async fn a_trim_that_starts_the_order_over_marks_the_journal_lost_whoever_made_its_entries() {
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
    let base = |commit, sequence| JournalBase {
        commit: Some(commit),
        sequence,
        state: Vec::new(),
        parts: Vec::new(),
    };
    let journal = async |phone: &mut TestClient| {
        phone
            .call(|peer| {
                peer.read::<be_block_protocol::Contents>(be_block_protocol::Query::Blocks {
                    blocks: vec![block],
                    contents: true,
                    held: Vec::new(),
                })
            })
            .await
            .unwrap()
            .journals
            .into_iter()
            .next()
            .flatten()
            .expect("the block has a journal to tell of")
    };
    phone.try_join_as(block, TYPE_BUILD).await.unwrap();
    phone
        .submit(block, 7, 1, 0, b"an edit".to_vec())
        .await
        .unwrap();
    assert!(!journal(&mut phone).await.lost);

    let started_over = JournalSeal {
        run: Run {
            order: Some(9),
            number: 1,
        },
        ..of_build(base(first.0, 1))
    };
    let trimmed = phone
        .trim(&author, block, first.clone(), started_over)
        .await;
    assert!(
        matches!(trimmed, Ok(PublishOutcome::Published(_))),
        "{trimmed:?}"
    );
    let told = journal(&mut phone).await;
    assert!(told.lost && told.entries.is_empty(), "{told:?}");

    phone
        .submit(block, 7, 2, 1, b"typed after".to_vec())
        .await
        .unwrap();
    let second = author.compose(b"saved again\n", 2_000, Some(first.0));
    let sealed = phone
        .seal(
            &author,
            block,
            second.0,
            second.1,
            Some(first.0),
            2_000,
            Some(of_build(base(second.0, 2))),
        )
        .await;
    assert!(
        matches!(sealed, Ok(PublishOutcome::Published(_))),
        "{sealed:?}"
    );
    assert_eq!(journal(&mut phone).await.entries.len(), 1);
}
