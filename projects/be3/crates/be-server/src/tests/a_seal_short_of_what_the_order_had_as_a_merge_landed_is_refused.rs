use be_block_protocol::{JournalBase, PublishOutcome};

use super::*;

/// A merge that lands starts a new run of the order, whose numbers go on. A seal of that run
/// holds all the order had numbered by then, or it is refused: of two seals, the one of the
/// later run then holds all the other does. One of the run before is refused whatever it holds,
/// and an edit made before the merge landed is numbered and kept as any other.
#[tokio::test]
async fn a_seal_short_of_what_the_order_had_as_a_merge_landed_is_refused() {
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
    for counter in 1..=3 {
        phone
            .submit(block, 7, counter, counter - 1, b"an edit".to_vec())
            .await
            .unwrap();
    }

    let mut head = first.0;
    let mut time = 1_000;
    let mut answered = Vec::new();
    // The merge holds the first entry of three, and starts run one.
    for (run, through) in [(1, 1), (1, 2), (0, 3), (1, 4), (1, 3), (1, 4), (2, 3)] {
        if answered.len() == 5 {
            phone
                .submit(block, 7, 4, 0, b"made before the merge".to_vec())
                .await
                .unwrap();
        }
        time += 1_000;
        let text = format!("run {run} through {through} at {time}\n");
        let seal = author.compose(text.as_bytes(), time, Some(head));
        let base = JournalBase {
            commit: Some(seal.0),
            sequence: through,
            state: Vec::new(),
            parts: Vec::new(),
        };
        let outcome = phone
            .seal(
                &author,
                block,
                seal.0,
                seal.1,
                Some(head),
                time,
                Some(in_run(base, TYPE_BUILD, run)),
            )
            .await
            .unwrap();
        answered.push(match outcome {
            PublishOutcome::Published(at) => {
                head = at;
                true
            }
            PublishOutcome::Rejected(at) => {
                assert_eq!(at, Some(head), "a seal refused leaves the head");
                false
            }
        });
    }
    assert_eq!(
        answered,
        [true, false, false, false, true, true, false],
        "the merge, a seal short of three, one of the run before, one past the order's last, \
         the first that holds all three, one past it, and a merge short of that one"
    );
}
