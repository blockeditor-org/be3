use be_type_text::{TextBlock, TextContent};

use super::*;

/// A seal made offline carries a session state larger than the server takes in a journal's base:
/// only its trim is refused for good. The commit goes without it, so nothing is set aside for the
/// person to restore, and the journal keeps its entries.
#[tokio::test]
async fn a_seal_whose_journal_base_the_server_never_takes_goes_without_it() {
    let harness = Harness::start().await;
    let phone = harness.owner("phone@example.com").await;
    let note = phone
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let head = phone
        .save(note, &TextBlock::of("first"), None)
        .await
        .unwrap()
        .published()
        .unwrap();
    phone
        .connection()
        .join_session(phone.organization(), note, BUILD)
        .await
        .unwrap();
    submitted(&phone, note, 1).await;

    let token = phone.token();
    phone.detach();
    let content = TextBlock::of("sealed through 1");
    let write = Write::encoded(TextContent::CONTENT_TYPE, content.parts(), Some(head))
        .seals_journal(Some(SealsJournal {
            commit: None,
            tag: BUILD,
            run: be_block_commit::Run::FIRST.number,
            through: 1,
            state: vec![0; 5 * 1024 * 1024],
            parts: Vec::new(),
        }));
    let Saved::Kept(kept) = phone.write(note, write).await.unwrap() else {
        panic!("a seal made offline is kept");
    };

    harness.reconnect(&phone, token).await;
    let drained = phone.drain(|_| false).await.unwrap();
    assert!(
        matches!(drained[..], [Drained::Published { head, .. }] if head == kept),
        "{drained:?}"
    );
    assert_eq!(phone.pending().operations, 0);
    assert_eq!(
        server_journal(&phone, note).await,
        Some((Some(head), 0, vec![1]))
    );
    harness.stop().await;
}
