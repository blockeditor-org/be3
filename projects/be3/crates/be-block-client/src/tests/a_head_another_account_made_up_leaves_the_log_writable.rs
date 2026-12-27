use super::*;

/// Any account can sign a head of a block's log that never was, so a fork against another
/// account's head is kept as the block's verdict but holds nothing: the server could not have
/// caused it alone. The log stays writable and readable, a comparison still asks the server,
/// and a verdict the server alone caused later takes its place and holds the log.
#[tokio::test]
async fn a_head_another_account_made_up_leaves_the_log_writable() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let ada = harness.member(&owner, "ada@example.com").await;
    let bo = harness.member(&owner, "bo@example.com").await;
    let chat = workspace(&ada, "Chat").await;
    ada.append(chat, "test.app", b"one", be_block_content::Along::default())
        .await
        .unwrap();
    assert_eq!(ada.read_log(chat, 0, 10).await.unwrap().head.size, 1);
    befriend(&ada, &bo).await;
    let made_up = |size: u64, root: [u8; 32]| SignedLogHead {
        account: bo.account(),
        head: be_block_protocol::LogHead {
            size,
            root: be_lib_parts::Hash::from_bytes(root),
        },
        signature: bo
            .keys()
            .identity()
            .sign(&crate::peer::forks::head_statement(
                ada.organization(),
                chat,
                size,
                &Hash::from_bytes(root),
            )),
    };
    let LogAgreement::Forked(fork) = ada
        .compare_log_head(chat, made_up(9, [7; 32]), HeadVia::Session)
        .await
        .unwrap()
    else {
        panic!("a longer head was taken as agreeing");
    };
    assert!(!fork.holds, "a head another account signed held the log");
    assert_eq!(ada.log_fork(chat), Some(fork));
    assert!(!ada.log_held(chat));

    assert!(matches!(
        ada.append(chat, "test.app", b"two", be_block_content::Along::default())
            .await
            .unwrap(),
        crate::Appended::Logged { seq: 1, .. }
    ));
    assert_eq!(ada.pending().operations, 0);
    let read = ada.read_log(chat, 0, 10).await.unwrap();
    assert_eq!(read.head.size, 2, "the log was read as if held");
    // The kept verdict answers nothing that holds no log: a true head is compared again, and
    // the server shows it agrees.
    let true_head = made_up(read.head.size, *read.head.root.as_bytes());
    assert_eq!(
        ada.compare_log_head(chat, true_head, HeadVia::Commit)
            .await
            .unwrap(),
        LogAgreement::Agrees,
        "a verdict that holds nothing answered a later comparison"
    );
    assert!(!ada.log_held(chat));

    // The server rolling the log back is a verdict that holds: it takes the made-up one's place.
    {
        let database = harness.database();
        be_server::log::forget(&database, ada.organization(), chat).unwrap();
        be_server::log::append(
            &database,
            ada.organization(),
            chat,
            ada.account(),
            vec![be_block_protocol::NewEntry {
                id: Uuid::new_v4(),
                payload: b"made up".to_vec(),
                signature: vec![1; 64],
            }],
            be_block_commit::now_milliseconds(),
        )
        .unwrap();
    }
    assert!(matches!(
        ada.read_log(chat, 0, 10).await,
        Err(ClientError::LogForked(block)) if block == chat
    ));
    assert!(
        matches!(ada.log_fork(chat), Some(fork) if fork.holds && fork.from == crate::HeadFrom::Server)
    );
    assert!(
        ada.log_held(chat),
        "a rollback after a made-up head left the log writable"
    );

    // A head this account's own key signed, told in a session, is no one else's word: a fork
    // against it holds.
    let notes = workspace(&ada, "Notes").await;
    ada.append(
        notes,
        "test.app",
        b"one",
        be_block_content::Along::default(),
    )
    .await
    .unwrap();
    assert_eq!(ada.read_log(notes, 0, 10).await.unwrap().head.size, 1);
    let root = [9; 32];
    let own = SignedLogHead {
        account: ada.account(),
        head: be_block_protocol::LogHead {
            size: 5,
            root: be_lib_parts::Hash::from_bytes(root),
        },
        signature: ada
            .keys()
            .identity()
            .sign(&crate::peer::forks::head_statement(
                ada.organization(),
                notes,
                5,
                &Hash::from_bytes(root),
            )),
    };
    assert!(matches!(
        ada.compare_log_head(notes, own, HeadVia::Session).await.unwrap(),
        LogAgreement::Forked(fork) if fork.holds
    ));
    assert!(ada.log_held(notes));
    harness.stop().await;
}
