use super::*;

/// Any account can sign a head of a block's log that never was, so a fork against another
/// account's head is kept as the block's verdict but holds nothing: the server could not have
/// caused it alone. The log stays writable and readable, and a comparison still asks the server.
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
            root: be_block_store::Hash::from_bytes(root),
        },
        signature: bo.keys().identity().sign_log_head(
            ada.organization().into_bytes(),
            chat.into_bytes(),
            size,
            &root,
        ),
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
    // Asked again, the server is asked again: the kept verdict is not taken as the answer.
    assert!(matches!(
        ada.compare_log_head(chat, made_up(2, [8; 32]), HeadVia::Commit)
            .await
            .unwrap(),
        LogAgreement::Forked(_)
    ));
    assert!(!ada.log_held(chat));
    harness.stop().await;
}
