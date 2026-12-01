use super::*;
use be_block_graph::{Access, THUMBNAIL_TYPE};

async fn create_thumbnail(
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
                    content_type: THUMBNAIL_TYPE,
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
async fn a_thumbnail_takes_exactly_the_access_of_the_block_it_pictures() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    owner.personal().await;
    let mut accounts = Vec::new();
    for email in [
        "editor@example.com",
        "viewer@example.com",
        "shared@example.com",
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
        (mut shared, shared_id),
    ]: [_; 3] = accounts.try_into().ok().unwrap();

    let folder = owner.create_block(BlockParent::Root).await;
    let note = owner.create_block(BlockParent::Block(folder)).await;
    let other = owner.create_block(BlockParent::Block(folder)).await;
    for (account, level) in [(editor_id, Access::Edit), (viewer_id, Access::View)] {
        let granted = owner.grant(folder, account, level).await;
        assert!(matches!(granted, Ok(())), "{granted:?}");
    }

    // Drawing one needs Edit on the block, and a block nested in a tree may have one.
    let (_, created) = create_thumbnail(&mut viewer, note).await;
    assert!(
        refused_as(&created, ErrorCode::PermissionDenied),
        "a viewer wrote a thumbnail every reader sees: {created:?}"
    );
    let (thumbnail, created) = create_thumbnail(&mut editor, note).await;
    assert!(created.is_ok(), "{created:?}");
    assert_eq!(owner.read_block(thumbnail).await.access, Access::Manage);
    assert_eq!(
        editor.read_block(thumbnail).await.access,
        Access::Edit,
        "drawing the thumbnail raised its author"
    );
    assert_eq!(viewer.read_block(thumbnail).await.access, Access::View);

    // A block shares its thumbnail with whoever it is shared with alone.
    let read = shared.try_read_block(thumbnail).await;
    assert!(read.is_err(), "a stranger read the thumbnail: {read:?}");
    let granted = owner.grant(note, shared_id, Access::View).await;
    assert!(matches!(granted, Ok(())), "{granted:?}");
    assert_eq!(shared.read_block(thumbnail).await.access, Access::View);

    // It takes no grants of its own, and a block holds one: once the block's metadata names it
    // (`THUMBNAIL`, a reference the server sees), another is refused.
    let granted = owner.grant(thumbnail, viewer_id, Access::Manage).await;
    assert!(
        refused_as(&granted, ErrorCode::InvalidRequest),
        "the thumbnail took a grant of its own: {granted:?}"
    );
    let referred = refer(&mut editor, note, vec![thumbnail]).await;
    assert!(referred.is_ok(), "{referred:?}");
    let (_, created) = create_thumbnail(&mut editor, note).await;
    assert!(
        refused_as(&created, ErrorCode::InvalidRequest),
        "a block took a second thumbnail: {created:?}"
    );

    // It stays under the block it pictures, even when its owner moves it.
    for target in [other, folder] {
        let moved = owner
            .move_keyed(thumbnail, BlockParent::Block(target), KeySet::default())
            .await;
        assert!(
            matches!(&moved, Err(error) if error.message.contains("stays under the block it belongs to")),
            "a thumbnail moved under another block: {moved:?}"
        );
    }
    let (_, created) = create_thumbnail(&mut owner, Uuid::nil()).await;
    assert!(created.is_err(), "a thumbnail was made under no block: {created:?}");

    harness.stop().await;
}
