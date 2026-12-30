use super::*;

/// What the server says lies in a block that does not read whole is copied, and the copy
/// references it, or it would lie in the trash there. What was deleted from it is not, nor is a picture of it, which
/// the copy then does not reference either.
#[test]
fn a_copy_has_what_lies_where_this_version_does_not_read() {
    with_another_device(|peer, _another, _shared, mut replicas| async move {
        let top = note(&peer, BlockParent::Root).await;
        let [kept, deleted] = [
            note(&peer, BlockParent::Block(top)).await,
            note(&peer, BlockParent::Block(top)).await,
        ];
        let picture = Uuid::now_v7();
        let (kind, parent) = (be_block_graph::THUMBNAIL_TYPE, BlockParent::Block(top));
        peer.create_block(picture, kind, parent, &Default::default(), false)
            .await
            .expect("it is made");
        name(&peer, top, &[kept, deleted, picture]).await;
        name(&peer, top, &[kept, picture]).await;
        let mut open = Meddling {
            modules: &mut replicas.modules,
            after: 0,
            misread: true,
            change: None,
        };
        let copied = collect(&peer, top, |_| false, For::Copy, &mut open).await;
        let blocks = copied.expect("it is collected").blocks;
        let ids: Vec<Uuid> = blocks.iter().map(|block| block.id).collect();
        assert_eq!(ids, [top, kept]);
        assert_eq!(blocks[0].references, [kept]);
    });
}
