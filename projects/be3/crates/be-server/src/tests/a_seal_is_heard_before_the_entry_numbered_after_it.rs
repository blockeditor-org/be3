use be_block_protocol::JournalBase;

use super::*;

/// A seal wins the head and trims the journal, and an edit is numbered before the participants
/// were told: each hears the seal first and the entry after it, as the server took them. Heard
/// the other way round, a seal that merged a head in would replace what a replacement numbered
/// after it put there.
#[tokio::test]
async fn a_seal_is_heard_before_the_entry_numbered_after_it() {
    let harness = Harness::start().await;
    let mut phone = harness.member("phone@example.com").await;
    let account = phone.id();
    let organization = phone.organization("notes").await;
    let block = phone.create_block(BlockParent::Root).await;
    let author = Author::new(account);
    let first = author.compose(b"saved\n", 1_000, None);
    let _ = phone
        .publish(&author, block, first.0, first.1, None, 1_000)
        .await;
    phone.join_session(block).await;
    let token = phone.token.clone();
    let mut laptop = harness.second_connection(&token, organization).await;
    laptop.join_session(block).await;
    let mut reader = harness.second_connection(&token, organization).await;
    laptop
        .submit(block, 2, 1, 0, b"an edit".to_vec())
        .await
        .unwrap();
    laptop.sequenced(block).await;

    // The seal's push is slow, as a busy server makes it.
    let _held = crate::sessions::hold_first_push(20_000);
    let second = author.compose(b"sealed through one\n", 2_000, Some(first.0));
    let base = JournalBase {
        commit: Some(second.0),
        sequence: 1,
        state: Vec::new(),
        parts: Vec::new(),
    };
    let sealing = phone.seal(
        &author,
        block,
        second.0,
        second.1.clone(),
        Some(first.0),
        2_000,
        Some(of_build(base)),
    );
    let submitting = async {
        // Once the store holds the seal, whether or not its publish was answered.
        while reader.read_block(block).await.head != Some(second.0) {}
        laptop
            .submit(block, 2, 2, 1, b"numbered after the seal".to_vec())
            .await
    };
    let (sealed, submitted) = futures_util::future::join(sealing, submitting).await;
    assert!(
        matches!(sealed, Ok(be_block_protocol::PublishOutcome::Published(_))),
        "{sealed:?}"
    );
    submitted.unwrap();
    let mut heard = Vec::new();
    while heard.len() < 2 {
        match laptop.notification().await {
            Notice::Sealed { through, .. } => heard.push(("sealed", through)),
            Notice::Sequenced { entry, .. } => heard.push(("numbered", entry.sequence)),
            _ => {}
        }
    }
    assert_eq!(heard, [("sealed", 1), ("numbered", 2)]);
}
