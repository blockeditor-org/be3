use be_type_text::{TextBlock, TextContent};

use super::*;

/// A seal made online carries a journal base naming a part the block does not hold: only its
/// trim is refused for good. The commit goes without it at once, as the drain sends one that
/// waited, and the next seal, whose base the server takes, trims the journal.
#[tokio::test]
async fn an_edit_sealed_online_is_saved_though_the_server_never_takes_its_journal_base() {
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

    let content = TextBlock::of("sealed through 1");
    let write = Write::encoded(TextContent::CONTENT_TYPE, content.parts(), Some(head))
        .seals_journal(Some(SealsJournal {
            commit: None,
            tag: BUILD,
            run: phone.first_run(),
            through: 1,
            state: Vec::new(),
            parts: vec![Hash::of(b"a part the block does not hold")],
        }));
    let saved = phone.write(note, write).await.unwrap();
    let Saved::Published(through_one) = saved else {
        panic!("the commit is taken without its trim: {saved:?}");
    };
    assert_eq!(phone.pending().operations, 0);
    assert_eq!(
        server_journal(&phone, note).await,
        Some((Some(head), 0, vec![1]))
    );

    submitted(&phone, note, 2).await;
    submitted(&phone, note, 3).await;
    let content = TextBlock::of("sealed through 2");
    let saved = phone
        .write(note, sealing(&phone, &content, through_one, 2))
        .await
        .unwrap();
    let Saved::Published(through_two) = saved else {
        panic!("the next seal is taken: {saved:?}");
    };
    assert_eq!(
        server_journal(&phone, note).await,
        Some((Some(through_two), 2, vec![3]))
    );
    harness.stop().await;
}
