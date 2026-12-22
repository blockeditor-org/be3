use be_block_protocol::JournalBase;

use super::*;

/// A run only ever grows, and a seal of an earlier one is refused: an editor's seal that named
/// the last run there is would have every seal after it refused. It is refused instead.
#[tokio::test]
async fn a_seal_that_names_a_run_far_past_the_journals_is_refused() {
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

    let mut answered = Vec::new();
    for (time, run) in [(2_000, u64::MAX), (3_000, 1)] {
        let text = format!("sealed in run {run}\n");
        let seal = author.compose(text.as_bytes(), time, Some(first.0));
        let base = JournalBase {
            commit: Some(seal.0),
            sequence: 1,
            state: Vec::new(),
            parts: Vec::new(),
        };
        let journal = Some(in_run(base, TYPE_BUILD, run));
        answered.push(
            phone
                .seal(
                    &author,
                    block,
                    seal.0,
                    seal.1,
                    Some(first.0),
                    time,
                    journal,
                )
                .await,
        );
    }
    assert!(
        matches!(
            answered[..],
            [Err(_), Ok(be_block_protocol::PublishOutcome::Published(_))]
        ),
        "{answered:?}"
    );
}
