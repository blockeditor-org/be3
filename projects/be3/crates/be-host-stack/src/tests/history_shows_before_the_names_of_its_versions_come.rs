use super::*;

/// The server lists a block's history and then sends none of its commits: the versions are listed
/// at once. The name of one comes with its commit, and listed again it is there.
#[test]
fn history_shows_before_the_names_of_its_versions_come() {
    let reads_objects = |method: be_wasm_ops::MethodId, args: &[u8]| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                .is_some_and(|asked| {
                    matches!(asked.query, be_block_protocol::Query::DownloadUrls { .. })
                })
    };
    let harness = Harness::relayed().on_manual_clock();
    let block = Uuid::new_v4();
    let driven = runtime();
    let local = tokio::task::LocalSet::new();
    let outside = local.block_on(&driven, async {
        let peer = outside_peer(harness.outside_config()).await;
        let made = peer.ensure::<CounterContent>(block, be_block_graph::BlockParent::Root);
        made.await.expect("the counter is made");
        let mut content = CounterContent::default();
        let mut head = peer.remote_head(block).await.expect("the head is read");
        for (by, name) in [(5, Some("Five")), (1, None), (1, None)] {
            content.apply(&Counter::add(by));
            let saved = match name {
                Some(name) => peer.bookmark(block, &content, head, name).await,
                None => peer.save(block, &content, head).await,
            };
            head = saved.expect("it is saved").published();
            assert!(head.is_some());
        }
        peer
    });
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 7);
    flush_and_send();

    drop(outside);

    let named = || {
        let listed = runtime().block_on(revisions::list(block));
        let listed = listed.expect("history is listed");
        assert!(listed.len() > 1, "every version is a row");
        listed.into_iter().find_map(|entry| entry.name)
    };
    let mut asked = harness.relay().count(reads_objects);
    harness.relay().hold_requests_at(Arc::new(reads_objects));
    assert_eq!(named(), None);
    let went = runtime()
        .block_on(asked.wait_for(|asked| *asked > 0))
        .is_ok();
    assert!(went, "it asked for what it lacks");
    assert_eq!(versions_read(block), 0);
    harness.relay().hold_requests(false);
    wait_until("the name came", |shared| {
        shared.versions_read.get(&block) == Some(&1)
    });
    assert_eq!(named().as_deref(), Some("Five"));
}
