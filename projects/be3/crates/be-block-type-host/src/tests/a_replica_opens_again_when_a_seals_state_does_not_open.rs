use super::*;

/// A replica hears that the journal starts from a seal, with a session state that does not open.
/// It cannot follow the order on from there: rather than take the seal under an empty state,
/// whose identities no other device has, it joins again and opens on the journal.
#[test]
fn a_replica_opens_again_when_a_seals_state_does_not_open() {
    use be_type_text::{TextBlock, TextContent};

    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<TextContent>(BlockParent::Root)
            .await
            .expect("the text is made");
        peer.save(block, &TextBlock::of("socks\n"), None)
            .await
            .expect("the text is published");
        replicas
            .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
            .await
            .expect("the text opens");
        step_until_replicas(&peer, &shared, &mut replicas, "joined", |replicas, _| {
            !replicas.joining() && replicas.status(block).is_some()
        })
        .await;

        let head = peer.local_head(block).expect("the text has a head");
        replicas.heard(
            (&peer, &shared),
            &be_block_client::Event::Sealed {
                block,
                commit: head,
                through: 1,
                run: peer.first_run(),
                head,
                on: Some(head),
                state: Some(b"not sealed with any key".to_vec()),
            },
        );
        assert!(replicas.joining(), "it joins again");
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "joined again",
            |replicas, _| !replicas.joining(),
        )
        .await;
        assert_eq!(
            text_of(&peer, &shared, &mut replicas, block).await,
            "socks\n"
        );
    });
}
