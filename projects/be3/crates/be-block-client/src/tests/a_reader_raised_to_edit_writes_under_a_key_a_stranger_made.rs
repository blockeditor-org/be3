use super::*;

/// A reader is served a log that hides whom it lowered, so a key made by an editor who is no
/// contact of theirs opens what is written since, and only their presence is relayed under it:
/// others see them, and no content of theirs is sealed so. Raised to Edit,
/// they are served the whole log, and write under that key.
#[tokio::test]
async fn a_reader_raised_to_edit_writes_under_a_key_a_stranger_made() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let maker = harness.member(&owner, "maker@example.com").await;
    let reader = harness.member(&owner, "reader@example.com").await;
    let gone = harness.member(&owner, "gone@example.com").await;
    assert!(reader.verified_identity(maker.account()).is_none());
    let note = owner.create::<TextContent>(BlockParent::Root).await;
    let note = note.unwrap();
    let identity = |peer: &Peer<MemoryStore>| owner.verified_identity(peer.account()).unwrap();
    for (peer, access) in [
        (&maker, Access::Edit),
        (&reader, Access::View),
        (&gone, Access::View),
    ] {
        let identity = identity(peer);
        let shared = owner.share(note, peer.account(), access, &identity);
        shared.await.unwrap();
    }
    let saved = owner.save(note, &TextBlock::of("before"), None).await;
    let head = saved.unwrap().published();
    text(&maker, note).await;
    text(&reader, note).await;
    let removed = owner.grant(note, gone.account(), Access::None).await;
    removed.unwrap();
    maker.access_log(note).await.unwrap();
    let saved = maker.save(note, &TextBlock::of("since"), head).await;
    let head = saved.unwrap().published();

    assert_eq!(text(&reader, note).await, "since");
    let relayed = reader.relay(note, None, b"here").await.map(|_| ());
    assert!(relayed.is_ok(), "{relayed:?}");
    let content = TextContent::CONTENT_TYPE;
    let sealed = reader
        .write_content(note, content, b"here".as_slice())
        .await;
    assert!(matches!(sealed, Err(ClientError::Locked(_))), "{sealed:?}");

    let raised = owner.grant(note, reader.account(), Access::Edit).await;
    raised.unwrap();
    let key = reader.summary(note).await.unwrap().key;
    let saved = reader.save(note, &TextBlock::of("theirs"), head).await;
    saved.unwrap().published().expect("it is saved");
    assert_eq!(
        owner.summary(note).await.unwrap().key,
        key,
        "under that key"
    );
    assert_eq!(text(&owner, note).await, "theirs");

    harness.stop().await;
}
