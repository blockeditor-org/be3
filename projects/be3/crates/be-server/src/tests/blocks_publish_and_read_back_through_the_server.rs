use super::*;

#[tokio::test]
async fn blocks_publish_and_read_back_through_the_server() {
    let harness = Harness::start().await;
    let mut client = harness.member("writer@example.com").await;
    let account = client.id();
    client.organization("notes").await;
    let author = Author::new(account);

    let block = client.create_block(BlockParent::Root).await;
    assert_eq!(client.read_block(block).await.head, None);

    let (first, chunks) = author.compose(b"first draft\n", minutes_ago(2), None);
    client
        .upload(&author.store, &author.objects_of(first, &chunks))
        .await;
    let response = client
        .call(|peer| {
            peer.write::<be_block_protocol::PublishOutcome>(be_block_protocol::Op::Publish {
                block,
                expected: None,
                commit: Some(be_block_protocol::NewCommit {
                    id: first,
                    parents: Vec::new(),
                    held: objects_change(&[], chunks.clone()),
                    whole: false,
                    time: minutes_ago(2),
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: None,
            })
        })
        .await;
    assert!(
        matches!(response, Ok(be_block_protocol::PublishOutcome::Published(head)) if head == first),
        "{response:?}"
    );
    assert_eq!(client.read_block(block).await.head, Some(first));

    let response = client.download(chunks[0]).await;
    let Ok(Some(_)) = response else {
        panic!("the published chunk was not readable: {response:?}");
    };

    let (second, next_chunks) = author.compose(b"second draft\n", minutes_ago(1), Some(first));
    let carried = author
        .objects_of(second, &next_chunks)
        .into_iter()
        .map(|hash| author.store.get(hash).unwrap().unwrap())
        .collect();
    let response = client
        .call(|peer| {
            peer.write::<be_block_protocol::PublishOutcome>(be_block_protocol::Op::Publish {
                block,
                expected: Some(first),
                commit: Some(be_block_protocol::NewCommit {
                    id: second,
                    parents: Some(first).into_iter().collect(),
                    held: objects_change(&chunks, next_chunks),
                    whole: false,
                    time: minutes_ago(1),
                    pinned: false,
                    objects: carried,
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: None,
            })
        })
        .await;
    assert!(
        matches!(
            response,
            Ok(be_block_protocol::PublishOutcome::Published(_))
        ),
        "{response:?}"
    );

    let history = client.history(block).await;
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].commit, second);
    assert_eq!(history[1].commit, first);

    harness.stop().await;
}
