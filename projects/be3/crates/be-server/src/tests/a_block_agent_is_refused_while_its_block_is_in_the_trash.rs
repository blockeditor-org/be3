use super::*;

#[tokio::test]
async fn a_block_agent_is_refused_while_its_block_is_in_the_trash() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let me = owner.id();
    let organization = owner.organization("team").await;
    let folder = owner.create_block(BlockParent::Root).await;
    let terminal = owner.create_block(BlockParent::Block(folder)).await;
    // A child is in the trash unless its parent holds it.
    let author = Author::new(me);
    let (head, chunks) = author.compose(b"the folder", 1_000, None);
    owner
        .upload(&author.store, &author.objects_of(head, &chunks))
        .await;
    let published = owner
        .call(|peer| {
            peer.write::<be_block_protocol::PublishOutcome>(be_block_protocol::Op::Publish {
                block: folder,
                expected: None,
                commit: Some(be_block_protocol::NewCommit {
                    id: head,
                    parents: Vec::new(),
                    held: objects_change(&[], chunks.clone()),
                    whole: false,
                    time: 1_000,
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: listing(&[], vec![terminal]),
                metadata: Vec::new(),
                journal: None,
            })
        })
        .await;
    assert!(published.is_ok(), "{published:?}");
    let (_, token) = owner.block_agent(organization, terminal).await.unwrap();

    for (trashed, parent) in [
        (terminal, BlockParent::Block(folder)),
        (folder, BlockParent::Root),
    ] {
        let mut agent = harness.second_connection(&token, organization).await;
        let response = owner
            .move_keyed(trashed, BlockParent::Detached, KeySet::default())
            .await;
        assert!(response.is_ok(), "{response:?}");
        agent.ended().await;

        // Signed in without listening: following its contacts would be refused too.
        let again = TestClient::unheard(&harness.socket(), &token).await;
        let Ok(mut again) = again else {
            panic!("the trash deleted the block's agent");
        };
        let response = again
            .call(|peer| {
                peer.read_in::<be_block_protocol::Listed>(
                    Some(organization),
                    Query::List {
                        listing: Listing::Children(BlockParent::Root),
                        after: None,
                    },
                )
            })
            .await;
        assert!(
            refused_as(&response, ErrorCode::PermissionDenied),
            "an agent read its organization while its block is in the trash: {response:?}"
        );

        owner
            .move_to(trashed, parent)
            .await
            .expect("restoring the block failed");
    }
    let mut agent = harness.second_connection(&token, organization).await;
    let response = agent.try_read_block(terminal).await;
    assert!(
        response.is_ok(),
        "a restored block's agent is still refused: {response:?}"
    );

    harness.stop().await;
}
