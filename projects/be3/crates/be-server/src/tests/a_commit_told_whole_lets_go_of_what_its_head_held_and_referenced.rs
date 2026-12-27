use super::*;

/// A client that cannot read a head says all its next commit holds and lists: the server lets go
/// of the rest, keeps what both hold and list, and counts it once.
#[tokio::test]
async fn a_commit_told_whole_lets_go_of_what_its_head_held_and_referenced() {
    let harness = Harness::start().await;
    let mut client = harness.member("resetter@example.com").await;
    let organization = client.organization("damage").await;
    let author = Author::new(client.id());
    let block = client.create_block(BlockParent::Root).await;
    let [gone, kept, new] = [
        client.create_block(BlockParent::Root).await,
        client.create_block(BlockParent::Root).await,
        client.create_block(BlockParent::Root).await,
    ];
    // Too long for one chunk, so both share those of its start.
    let shared: Vec<u8> = (0..16 * 1024u32)
        .map(|at| (at.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let mut publish = async |end: &[u8], expected: Option<CommitId>, references| {
        let text = [&shared, end].concat();
        let (commit, chunks) = author.compose(&text, 1_000, expected);
        let objects = author.objects_of(commit, &chunks);
        client.upload(&author.store, &objects).await;
        let outcome = client
            .call(|peer| {
                peer.write::<be_block_protocol::PublishOutcome>(be_block_protocol::Op::Publish {
                    block,
                    expected,
                    commit: Some(be_block_protocol::NewCommit {
                        id: commit,
                        parents: expected.into_iter().collect(),
                        held: objects_change(&[], chunks),
                        whole: expected.is_some(),
                        time: 1_000,
                        pinned: false,
                        objects: Vec::new(),
                        log_through: None,
                    }),
                    references: listing(&[], references),
                    metadata: Vec::new(),
                    journal: None,
                })
            })
            .await;
        assert_eq!(
            outcome.ok(),
            Some(be_block_protocol::PublishOutcome::Published(commit))
        );
        (commit, objects)
    };
    let (first, before) = publish(b"first", None, vec![gone, kept]).await;
    let (_, after) = publish(b"second", Some(first), vec![kept, new]).await;

    assert_eq!(
        harness.kept_references(organization, block).await,
        [kept, new]
    );
    let bytes = |hash: &Hash| author.store.get(*hash).unwrap().unwrap().len() as u64;
    let summary = client.read_block(block).await;
    assert_eq!(summary.size, after.iter().map(bytes).sum::<u64>());
    assert!(before.iter().any(|hash| after.contains(hash)));
    for hash in before.iter().chain(&after) {
        let held = client.download(*hash).await;
        assert_eq!(
            matches!(held, Ok(Some(_))),
            after.contains(hash),
            "{held:?}"
        );
    }

    harness.stop().await;
}
