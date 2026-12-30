use super::*;

/// What was deleted, or never named, does not come along, and refuses nothing: on a local account
/// too, where no server says what is deleted.
#[test]
fn a_copy_leaves_out_what_lies_in_the_trash() {
    with_another_device(|peer, _another, _shared, mut replicas| async move {
        leaves_out_the_trash(&peer, &mut replicas.modules).await;
        let secret = be_block_keys::RecoveryPhrase::generate().secret();
        let local = Peer::local(
            PeerConfig::new("", secret, Credentials::Header).refs(RefsDb::memory()),
            Uuid::now_v7(),
            Uuid::now_v7(),
            MemoryStore::new(),
        );
        let local = local.expect("a local account opens");
        leaves_out_the_trash(&local, &mut replicas.modules).await;
    });
}

async fn leaves_out_the_trash(peer: &Peer<MemoryStore>, modules: &mut crate::Modules) {
    let top = note(peer, BlockParent::Root).await;
    let kept = note(peer, BlockParent::Block(top)).await;
    let [settings, secret] = [(); 2].map(|()| Uuid::now_v7());
    let mut names = be_block_content::BlockMetadata::default();
    names.insert(
        &be_block_content::metadata::SETTINGS,
        &be_block_content::be_block_model::BlockRef(secret),
    );
    // Only settings hold what their author alone reads.
    for (block, kind, parent, metadata, owner_only) in [
        (settings, be_block_graph::SETTINGS_TYPE, top, names, false),
        (
            secret,
            TextContent::CONTENT_TYPE,
            settings,
            Default::default(),
            true,
        ),
    ] {
        let parent = BlockParent::Block(parent);
        let made = peer.create_block(block, kind, parent, &metadata, owner_only);
        made.await.expect("it is made");
    }
    name(peer, top, &[kept, settings]).await;
    let refused = collect(peer, top, |_| false, For::Copy, modules).await;
    assert!(
        matches!(refused, Err(NotCollected::OwnerOnly)),
        "{refused:?}"
    );

    name(peer, top, &[kept]).await;
    let copied = collect(peer, top, |_| false, For::Copy, modules).await;
    let copied = copied.expect("the secret is in the trash").blocks;
    let ids: Vec<Uuid> = copied.iter().map(|block| block.id).collect();
    assert_eq!(ids, [top, kept]);
}
