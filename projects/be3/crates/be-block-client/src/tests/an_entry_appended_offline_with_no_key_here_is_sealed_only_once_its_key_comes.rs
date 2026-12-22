use super::*;

/// An entry appended offline to a block whose key this device does not hold yet is kept as
/// written (`Op::Unsealed`) and shown as kept. A drain seals it right before sending it and never
/// sends it unsealed: while the device still cannot get the key, nothing of it goes out and it
/// waits; once it can, it is sealed and sent.
#[tokio::test]
async fn an_entry_appended_offline_with_no_key_here_is_sealed_only_once_its_key_comes() {
    let harness = Harness::start().await;
    let server = harness
        .url
        .trim_start_matches("ws://")
        .parse()
        .expect("the server listens on an address");
    let relay = be_block_fault_relay::Relay::start(server);
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;

    // The owner's new device, through the relay, offline before it asked for the chat's key.
    let refs = refs::RefsDb::memory();
    let config = PeerConfig::new(
        &relay.url(),
        owner.keys().identity().clone(),
        Credentials::Token(owner.token()),
    )
    .organization(Some(owner.organization()))
    .chunker(ChunkerConfig::SMALL)
    .refs(refs.clone());
    let phone = Peer::connect(config, MemoryStore::new()).await.unwrap();
    phone.detach();
    let kept = phone
        .append(
            chat,
            "test.app",
            b"sealed later",
            be_block_content::Along::default(),
        )
        .await
        .unwrap();
    let Appended::Kept { id } = kept else {
        panic!("an entry made offline with no key was not kept: {kept:?}");
    };
    assert_eq!(
        phone.unsealed_entries(chat),
        [id],
        "kept as written, with no key to seal it"
    );
    assert_eq!(
        phone
            .kept_entries(chat)
            .iter()
            .map(|entry| (entry.id, entry.payload.clone()))
            .collect::<Vec<_>>(),
        [(id, b"sealed later".to_vec())],
        "it shows as kept"
    );

    // Back online, but every read of keys is dropped on its way: the drain cannot get the key,
    // and sends nothing of the entry.
    relay.refuse(Some(std::sync::Arc::new(|method, args| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::wire::decode::<
                be_wasm_ops::wire::Schema,
                be_block_protocol::server::__args::ServerReadArgs,
            >(args)
            .is_some_and(|asked| matches!(asked.query, be_block_protocol::Query::Keys { .. }))
    })));
    // Connecting reads its keys, which ends the connection as it does.
    let _ = attach(&relay, &phone, owner.token()).await;
    let drained = phone.drain(|_| false).await;
    assert!(
        drained.as_ref().map_or(true, |drained| !drained
            .iter()
            .any(|outcome| matches!(outcome, Drained::Appended { .. }))),
        "nothing of it went out: {drained:?}"
    );
    assert_eq!(
        phone.unsealed_entries(chat),
        [id],
        "it still waits, unsealed"
    );
    assert_eq!(
        owner.read_log(chat, 0, 10).await.unwrap().head.size,
        0,
        "the server holds nothing of it"
    );

    // Once the key can be had, the drain seals it and sends it.
    relay.refuse(None);
    // The refused reads ended the connection: the device connects again.
    attach(&relay, &phone, owner.token()).await.unwrap();
    let drained = phone.drain(|_| false).await.unwrap();
    assert!(
        drained
            .iter()
            .any(|outcome| matches!(outcome, Drained::Appended { id: sent, .. } if *sent == id)),
        "sealed and sent once its key came: {drained:?}"
    );
    assert!(phone.unsealed_entries(chat).is_empty());
    let read = owner.read_log(chat, 0, 10).await.unwrap();
    assert_eq!(
        read.entries
            .iter()
            .map(|logged| logged.bytes().unwrap().to_vec())
            .collect::<Vec<_>>(),
        [b"sealed later".to_vec()]
    );
    harness.stop().await;
}

/// `phone` connected again through `relay`, signed in with `token`.
async fn attach(
    relay: &be_block_fault_relay::Relay,
    phone: &Peer<MemoryStore>,
    token: String,
) -> Result<(), ClientError> {
    let (connection, signed_in) =
        Connection::connect(&relay.url(), &Clock::real(), &Credentials::Token(token))
            .await
            .expect("the server signs the device in");
    phone.attach(connection, signed_in.token.0).await
}
