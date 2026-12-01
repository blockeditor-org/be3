use super::*;
use be_block_graph::{Access, SEARCH_INDEX_TYPE};

async fn create_index(
    client: &mut TestClient,
    parent: Uuid,
) -> (Uuid, Result<BlockSummary, Error>) {
    let block = Uuid::new_v4();
    let key = Uuid::new_v4();
    let root = client.root(block);
    let placement = client.placement(block, BlockParent::Block(parent)).await;
    let response = client
        .call(|peer| {
            peer.write_all::<be_block_protocol::BlockSummary>(vec![
                be_block_protocol::Op::CreateBlock {
                    block,
                    content_type: SEARCH_INDEX_TYPE,
                    parent: BlockParent::Block(parent),
                    metadata: Vec::new(),
                    references: Vec::new(),
                    key,
                    owner_only: false,
                    root,
                    placement,
                },
                be_block_protocol::Op::PutKeys(be_block_protocol::PutKeys::Rows(KeySet {
                    keys: vec![row(key, block, KeyKind::Data)],
                    wrapped: Vec::new(),
                })),
            ])
        })
        .await;
    (block, response)
}

fn refused_with<T: std::fmt::Debug>(response: &Result<T, Error>, message: &str) -> bool {
    matches!(response, Err(error) if error.code == ErrorCode::InvalidRequest && error.message.contains(message))
}

async fn refer(
    client: &mut TestClient,
    block: Uuid,
    references: Vec<Uuid>,
) -> Result<BlockSummary, Error> {
    client
        .call(|peer| {
            peer.write::<be_block_protocol::BlockSummary>(be_block_protocol::Op::Publish {
                block,
                expected: None,
                commit: None,
                references: be_block_protocol::ReferenceChange::between(&[], &references),
                metadata: Vec::new(),
                journal: None,
            })
        })
        .await
}

#[tokio::test]
async fn a_search_index_takes_exactly_the_access_of_the_block_it_indexes() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    owner.personal().await;
    let mut accounts = Vec::new();
    for email in [
        "editor@example.com",
        "viewer@example.com",
        "inside@example.com",
    ] {
        let mut client = harness.member(email).await;
        let account = client.id();
        client.personal().await;
        let link = owner.link().await;
        let _ = client.accept(link, &[]).await;
        accounts.push((client, account));
    }
    let [
        (mut editor, editor_id),
        (mut viewer, viewer_id),
        (mut inside, inside_id),
    ]: [_; 3] = accounts.try_into().ok().unwrap();

    let workspace = owner.create_block(BlockParent::Root).await;
    let note = owner.create_block(BlockParent::Block(workspace)).await;
    for (account, level) in [(editor_id, Access::Edit), (viewer_id, Access::View)] {
        let granted = owner.grant(workspace, account, level).await;
        assert!(matches!(granted, Ok(())), "{granted:?}");
    }
    let granted = owner.grant(note, inside_id, Access::Manage).await;
    assert!(matches!(granted, Ok(())), "{granted:?}");

    let (_, created) = create_index(&mut viewer, workspace).await;
    assert!(
        refused_as(&created, ErrorCode::PermissionDenied),
        "a viewer made the workspace's index: {created:?}"
    );
    let (index, created) = create_index(&mut editor, workspace).await;
    assert!(created.is_ok(), "{created:?}");
    let referred = refer(&mut owner, workspace, vec![note, index]).await;
    assert!(referred.is_ok(), "{referred:?}");

    assert_eq!(owner.read_block(index).await.access, Access::Manage);
    assert_eq!(
        editor.read_block(index).await.access,
        Access::Edit,
        "authoring the index raised its author"
    );
    assert_eq!(viewer.read_block(index).await.access, Access::View);
    let read = inside.try_read_block(index).await;
    assert!(
        read.is_err(),
        "a block shared alone opened the tree's index: {read:?}"
    );

    let granted = owner.grant(index, viewer_id, Access::Manage).await;
    assert!(
        refused_as(&granted, ErrorCode::InvalidRequest),
        "the index took a grant of its own: {granted:?}"
    );
    let granted = owner.grant(index, inside_id, Access::View).await;
    assert!(
        refused_as(&granted, ErrorCode::InvalidRequest),
        "the index took a grant of its own: {granted:?}"
    );
    assert_eq!(viewer.read_block(index).await.access, Access::View);

    let (_, created) = create_index(&mut editor, workspace).await;
    assert!(
        refused_as(&created, ErrorCode::InvalidRequest),
        "a block took a second index: {created:?}"
    );
    let (_, created) = create_index(&mut editor, note).await;
    assert!(
        refused_as(&created, ErrorCode::InvalidRequest),
        "an index was made under a block inside a tree: {created:?}"
    );
    let second = owner.create_block(BlockParent::Root).await;
    let third = owner.create_block(BlockParent::Root).await;
    for block in [second, third] {
        let granted = owner.grant(block, editor_id, Access::Edit).await;
        assert!(matches!(granted, Ok(())), "{granted:?}");
    }
    let (loose, created) = create_index(&mut editor, second).await;
    assert!(created.is_ok(), "{created:?}");
    for target in [workspace, third, note] {
        let moved = editor
            .move_keyed(loose, BlockParent::Block(target), KeySet::default())
            .await;
        assert!(
            moved.is_err(),
            "an index moved under another block: {moved:?}"
        );
    }
    // The owner may move it (Manage skips the access checks), so which check refuses shows.
    let child = owner.create_block(BlockParent::Block(second)).await;
    for target in [child, third, workspace] {
        let moved = owner
            .move_keyed(loose, BlockParent::Block(target), KeySet::default())
            .await;
        assert!(
            refused_with(&moved, "stays under the block it belongs to"),
            "the owner moved an index under another block: {moved:?}"
        );
    }
    // Never detached either, where its author's Manage would outlive their access to the tree,
    // and it takes no share link.
    let moved = owner
        .move_keyed(loose, BlockParent::Detached, KeySet::default())
        .await;
    assert!(
        refused_with(&moved, "stays under the block it belongs to"),
        "the owner detached an index: {moved:?}"
    );
    let linked = owner
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::CreateShareLink {
                link: Uuid::new_v4(),
                block: loose,
                sealed: vec![0; 32],
                signed: vec![0; 32],
            })
        })
        .await;
    assert!(
        matches!(&linked, Err(error) if error.message.contains("has no share link")),
        "an index took a share link: {linked:?}"
    );
    let (_, created) = create_index(&mut owner, child).await;
    assert!(
        refused_with(&created, "under a top-level block"),
        "an index was made under a nested block: {created:?}"
    );
    let referred = refer(&mut viewer, workspace, vec![note, index]).await;
    assert!(
        refused_as(&referred, ErrorCode::PermissionDenied),
        "a viewer changed what the workspace refers to: {referred:?}"
    );

    harness.stop().await;
}
