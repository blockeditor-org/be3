use super::*;

/// Bob loses access while Carol's device is away, holding a key he holds. Back, it asks whether
/// that key is outdated, and again while the server has yet to answer its read of the team's
/// log: the second is not answered by what was kept of the log, which has Bob's grant in it.
#[tokio::test]
async fn a_key_judged_while_the_log_it_goes_by_is_being_read_waits_for_the_read() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let carol = harness.member(&admin, "carol@example.com").await;
    let bob = harness.member(&admin, "bob@example.com").await;
    let team = workspace(&admin, "Team").await;
    let note = admin
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    admin
        .save(note, &TextBlock::of("before"), None)
        .await
        .unwrap();
    admin
        .grant(team, carol.account(), Access::Edit)
        .await
        .unwrap();
    admin
        .grant(team, bob.account(), Access::View)
        .await
        .unwrap();
    admin.tend().await.unwrap();

    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let server = harness
        .url
        .trim_start_matches("ws://")
        .parse()
        .expect("the server listens on an address");
    let relay = be_block_fault_relay::Relay::start(server);
    let config = || PeerConfig {
        url: relay.url(),
        ..harness.config(&carol, &refs)
    };
    let device = Peer::connect(config(), store.clone()).await.unwrap();
    assert_eq!(text(&device, note).await, "before");
    let shared = device.sealing_key(note).await.unwrap();
    drop(device);
    admin
        .grant(team, bob.account(), Access::None)
        .await
        .unwrap();

    let device = Peer::connect(config(), store).await.unwrap();
    let reads_the_log = move |method: be_wasm_ops::MethodId, args: &[u8]| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                .is_some_and(|asked| {
                    matches!(
                        asked.query,
                        be_block_protocol::Query::Log { log: Some(log), .. } if log == team
                    )
                })
    };
    relay.hold_requests_at(std::sync::Arc::new(reads_the_log));
    let mut reads = relay.count(reads_the_log);
    let mut first = std::pin::pin!(device.key_outdated(note, shared));
    tokio::select! {
        read = reads.wait_for(|reads| *reads > 0) => {
            read.unwrap();
        }
        outdated = &mut first => panic!("the key was judged with no read of the log: {outdated:?}"),
    }
    let mut second = std::pin::pin!(device.key_outdated(note, shared));
    assert!(
        futures_util::poll!(&mut second).is_pending(),
        "the key was judged by the log as it was before its read answered"
    );
    relay.hold_requests(false);
    let (first, second) = tokio::join!(first, second);
    assert!(first.unwrap(), "the log shows the revocation");
    assert!(second.unwrap(), "the log shows the revocation");
    harness.stop().await;
}
