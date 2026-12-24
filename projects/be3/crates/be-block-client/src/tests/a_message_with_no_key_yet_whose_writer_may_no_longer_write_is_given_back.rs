use super::*;

/// A message written offline on a device that holds no key to seal it with, by someone who may
/// only read there since: no key to write with comes, so it is given back as one sealed is,
/// rather than wait unseen.
#[tokio::test]
async fn a_message_with_no_key_yet_whose_writer_may_no_longer_write_is_given_back() {
    let away = Away::start().await;
    let config = PeerConfig::new(
        &away.harness.url,
        away.member.keys().identity().clone(),
        Credentials::Token(away.member.token()),
    )
    .organization(Some(away.member.organization()))
    .chunker(ChunkerConfig::SMALL);
    let phone = Peer::connect(config, MemoryStore::new()).await.unwrap();
    phone.detach();
    let along = be_block_content::Along::default();
    let kept = phone.append(away.team, "test.app", b"said", along).await;
    let Ok(Appended::Kept { id }) = kept else {
        panic!("an entry said offline is kept: {kept:?}");
    };
    assert_eq!(phone.unsealed_entries(away.team), [id]);
    away.grant(Access::View).await;
    away.back(&phone).await;
    let drained = phone.drain(|_| false).await.unwrap();
    assert!(
        matches!(
            drained[..],
            [Drained::NotAppended {
                id: given_back,
                code: be_block_protocol::ErrorCode::PermissionDenied,
                ..
            }] if given_back == id
        ),
        "{drained:?}"
    );
    assert!(phone.unsealed_entries(away.team).is_empty());
    assert_eq!(phone.unsent().len(), 1, "it is listed among the unsent");

    away.harness.stop().await;
}
