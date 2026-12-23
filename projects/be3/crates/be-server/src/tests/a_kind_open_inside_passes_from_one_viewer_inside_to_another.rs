use super::*;
use be_block_graph::{ANYONE_INSIDE, Access, SETTINGS_TYPE};

async fn create_under(client: &mut TestClient, content_type: Uuid, parent: Uuid) -> Uuid {
    let block = Uuid::new_v4();
    let key = Uuid::new_v4();
    let root = client.root(block);
    let placement = client.placement(block, BlockParent::Block(parent)).await;
    let response = client
        .call(|peer| {
            peer.write_all::<be_block_protocol::BlockSummary>(vec![
                be_block_protocol::Op::CreateBlock {
                    block,
                    content_type,
                    parent: BlockParent::Block(parent),
                    metadata: Vec::new(),
                    references: Vec::new(),
                    key,
                    owner_only: false,
                    root: root.clone(),
                    placement,
                },
                be_block_protocol::Op::PutKeys(be_block_protocol::PutKeys::Rows(KeySet {
                    keys: vec![row(key, block, KeyKind::Data)],
                    wrapped: Vec::new(),
                })),
            ])
        })
        .await;
    assert!(response.is_ok(), "{response:?}");
    block
}

async fn unsealed(client: &mut TestClient) -> Vec<(Uuid, Uuid)> {
    let response = client.key_work().await;
    let Ok(work) = response else {
        panic!("reading key work failed: {response:?}");
    };
    work.unsealed
        .iter()
        .map(|unsealed| (unsealed.key, unsealed.account))
        .collect()
}

async fn put(client: &mut TestClient, wrapped: Vec<WrappedKey>) -> Result<(), Error> {
    client
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::PutKeys(
                be_block_protocol::PutKeys::Rows(KeySet {
                    keys: Vec::new(),
                    wrapped,
                }),
            ))
        })
        .await
}

#[tokio::test]
async fn a_kind_open_inside_passes_from_one_viewer_inside_to_another() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    owner.personal().await;
    let mut sharer = harness.member("sharer@example.com").await;
    let sharer_id = sharer.id();
    sharer.personal().await;
    let mut viewer = harness.member("viewer@example.com").await;
    let viewer_id = viewer.id();
    viewer.personal().await;
    let link = owner.link().await;
    let _ = sharer.accept(link, &[]).await;
    let link = sharer.link().await;
    let _ = viewer.accept(link, &[]).await;

    let workspace = owner.create_block(BlockParent::Root).await;
    let folder = owner.create_block(BlockParent::Block(workspace)).await;
    let note = owner.create_block(BlockParent::Block(folder)).await;
    let settings = create_under(&mut owner, SETTINGS_TYPE, workspace).await;
    let kind = create_under(&mut owner, Uuid::from_u128(0x7a65), settings).await;
    let granted = owner.grant(folder, sharer_id, Access::Manage).await;
    assert!(matches!(granted, Ok(())), "{granted:?}");
    let granted = sharer.grant(note, viewer_id, Access::View).await;
    assert!(matches!(granted, Ok(())), "{granted:?}");
    let opened = owner.grant(kind, ANYONE_INSIDE, Access::View).await;
    assert!(matches!(opened, Ok(())), "{opened:?}");

    let key = Uuid::new_v4();
    let stored = owner
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::PutKeys(
                be_block_protocol::PutKeys::Rows(KeySet {
                    keys: vec![row(key, kind, KeyKind::Scope)],
                    wrapped: vec![wrap(key, WrappedBy::Account(sharer_id), b"for the sharer")],
                }),
            ))
        })
        .await;
    assert!(matches!(stored, Ok(())), "{stored:?}");

    assert!(
        unsealed(&mut sharer).await.contains(&(key, viewer_id)),
        "the viewer is nobody's contact but the sharer's, and the sharer is not asked to pass the kind on"
    );
    let from_sharer = |sealed: &[u8]| WrappedKey {
        sealed_by: Some(test_secret(sharer_id).public().0),
        ..wrap(key, WrappedBy::Account(viewer_id), sealed)
    };
    let passed = put(
        &mut sharer,
        vec![from_sharer(b"for the viewer")],
    )
    .await;
    assert!(matches!(passed, Ok(())), "{passed:?}");
    assert!(!unsealed(&mut sharer).await.contains(&(key, viewer_id)));
    assert!(!unsealed(&mut owner).await.contains(&(key, viewer_id)));

    // A seal to a key the viewer replaced is due again, from its sender or an editor: another
    // viewer's takes no place of it, as the viewer may still open it with the retired secret.
    let stale = |sender: Uuid| {
        metadata_database(&harness.directory)
            .execute(
                "UPDATE wrapped_keys SET sender = ?1, sealed_to = zeroblob(32)
                 WHERE key_id = ?2 AND wrapped_by = ?3",
                [
                    sender.to_string(),
                    key.to_string(),
                    format!("account:{viewer_id}"),
                ],
            )
            .unwrap();
    };
    for (sender, replaced) in [(owner.id(), false), (sharer_id, true)] {
        stale(sender);
        assert!(unsealed(&mut sharer).await.contains(&(key, viewer_id)));
        let again = put(
            &mut sharer,
            vec![from_sharer(b"for the viewer again")],
        )
        .await;
        assert!(matches!(again, Ok(())), "{again:?}");
        assert_eq!(
            !unsealed(&mut sharer).await.contains(&(key, viewer_id)),
            replaced
        );
    }

    let other = Uuid::new_v4();
    let stored = owner
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::PutKeys(
                be_block_protocol::PutKeys::Rows(KeySet {
                    keys: vec![row(other, note, KeyKind::Scope)],
                    wrapped: vec![wrap(
                        other,
                        WrappedBy::Account(sharer_id),
                        b"for the sharer",
                    )],
                }),
            ))
        })
        .await;
    assert!(matches!(stored, Ok(())), "{stored:?}");
    let refused = put(
        &mut viewer,
        vec![wrap(other, WrappedBy::Account(sharer_id), b"from a viewer")],
    )
    .await;
    assert!(
        refused_as(&refused, ErrorCode::PermissionDenied),
        "a viewer passed on a key that is not a kind open inside: {refused:?}"
    );

    harness.stop().await;
}
