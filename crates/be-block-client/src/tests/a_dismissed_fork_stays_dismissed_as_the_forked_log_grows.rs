use super::*;

/// A verdict the person dismissed stays dismissed while the log the server forked goes on
/// growing past where it parted from this device's: each later read judges the longer head
/// against the kept one, and the server proves it extends the head the dismissed verdict names.
/// A head that does not extend it, the log rewritten again, is a verdict of its own.
#[tokio::test]
async fn a_dismissed_fork_stays_dismissed_as_the_forked_log_grows() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    for text in ["one", "two"] {
        owner
            .append(
                chat,
                "test.app",
                text.as_bytes(),
                be_block_content::Along::default(),
            )
            .await
            .unwrap();
    }
    assert_eq!(owner.read_log(chat, 0, 10).await.unwrap().head.size, 2);
    let made_up = |count: usize| -> Vec<be_block_protocol::NewEntry> {
        (0..count)
            .map(|index| be_block_protocol::NewEntry {
                id: Uuid::new_v4(),
                payload: format!("made up {index}").into_bytes(),
                signature: vec![1; 64],
            })
            .collect()
    };
    let append = |entries| {
        be_server::log::append(
            &harness.database(),
            owner.organization(),
            chat,
            owner.account(),
            entries,
            be_block_commit::now_milliseconds(),
        )
        .unwrap();
    };
    let rewrite = |count: usize| {
        be_server::log::forget(&harness.database(), owner.organization(), chat).unwrap();
        append(made_up(count));
    };
    // Rewritten longer than the kept head: a verdict, which the person dismisses.
    rewrite(3);
    assert!(owner.read_log(chat, 2, 10).await.is_err());
    let first = owner.log_fork(chat).expect("the rewritten log left a verdict");
    assert_eq!(first.theirs.size, 3);
    assert!(owner.dismiss_log_fork(chat).unwrap());

    // The forked log grows: the same fork, kept against the longer head and still dismissed.
    append(made_up(2));
    assert!(owner.read_log(chat, 2, 10).await.is_err());
    let grown = owner.log_fork(chat).expect("the verdict is kept");
    assert_eq!(grown.theirs.size, 5, "the verdict follows the grown log");
    assert_eq!(grown.ours, first.ours);
    assert!(grown.dismissed, "a fork that only grew showed again");

    // Rewritten again: the new head does not extend the dismissed one, and shows.
    rewrite(6);
    assert!(owner.read_log(chat, 2, 10).await.is_err());
    let again = owner.log_fork(chat).expect("the verdict is kept");
    assert_eq!(again.theirs.size, 6);
    assert!(!again.dismissed, "a log rewritten again stayed hidden");
    harness.stop().await;
}
