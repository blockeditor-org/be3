use super::*;

/// A dismissed verdict grows only against the head its growth was proved from: one kept
/// meanwhile (another read's) is not replaced unproved. A head the server cannot prove grows
/// the dismissed one shows the doubt again, and a server that cannot be reached to prove it
/// leaves the dismissed verdict as it was and the read failing.
#[tokio::test]
async fn a_dismissed_fork_grows_only_against_the_head_proved() {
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
    let database = harness.database();
    be_server::log::forget(&database, owner.organization(), chat).unwrap();
    be_server::log::append(
        &database,
        owner.organization(),
        chat,
        owner.account(),
        (0..3)
            .map(|index| be_block_protocol::NewEntry {
                id: Uuid::new_v4(),
                payload: format!("made up {index}").into_bytes(),
                signature: vec![1; 64],
            })
            .collect(),
        be_block_commit::now_milliseconds(),
    )
    .unwrap();
    assert!(owner.read_log(chat, 2, 10).await.is_err());
    assert!(owner.dismiss_log_fork(chat).unwrap());
    let dismissed = owner.log_fork(chat).expect("the rewritten log left a verdict");
    assert_eq!(dismissed.theirs.size, 3);
    let longer = |size: u64, root: u8| crate::LogFork {
        theirs: crate::KeptLogHead {
            size,
            root: [root; 32],
            frontier: None,
        },
        dismissed: true,
        ..dismissed.clone()
    };

    // Proved against a head the verdict no longer names, nothing grows.
    let refs = owner.kept_refs();
    let elsewhere = crate::KeptLogHead {
        size: 4,
        root: [4; 32],
        frontier: None,
    };
    assert!(!refs.fork_grew(longer(9, 9), &elsewhere).unwrap());
    assert_eq!(owner.log_fork(chat), Some(dismissed.clone()));
    assert!(refs.fork_grew(longer(9, 9), &dismissed.theirs).unwrap());
    assert!(
        !refs.fork_grew(longer(12, 12), &dismissed.theirs).unwrap(),
        "a growth proved from the head another took the place of was kept"
    );
    assert_eq!(owner.log_fork(chat).unwrap().theirs.size, 9);

    // A head the server cannot prove grows the dismissed one shows.
    let grown = owner.log_fork(chat).unwrap();
    let unproved = crate::LogFork {
        dismissed: false,
        ..longer(15, 15)
    };
    owner.detach();
    assert!(
        owner.keep_verdict(unproved.clone()).await.is_err(),
        "a growth the server could not be asked to prove was judged"
    );
    assert_eq!(owner.log_fork(chat), Some(grown), "the dismissed verdict stays");
    harness.reconnect(&owner, owner.token()).await;
    let kept = owner.keep_verdict(unproved).await.unwrap();
    assert_eq!(kept.theirs.size, 15);
    assert!(
        !kept.dismissed && !owner.log_fork(chat).unwrap().dismissed,
        "a head the server could not prove extends the dismissed one stayed hidden"
    );
    harness.stop().await;
}
