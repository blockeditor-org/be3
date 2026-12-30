use super::*;

/// Whatever another device does between two things a copy reads, it is of the tree as it was at
/// one time: each block in it lies in the one that names it, and it names none that was left out.
#[test]
fn a_copy_made_while_blocks_move_in_it_links_to_none_of_the_original() {
    with_another_device(|peer, another, _shared, mut replicas| async move {
        for into in [None, Some(1), Some(0)] {
            let mut meddled = true;
            let mut after = 0;
            while meddled {
                let top = note(&another, BlockParent::Root).await;
                let [first, second] = [
                    note(&another, BlockParent::Block(top)).await,
                    note(&another, BlockParent::Block(top)).await,
                ];
                let moved = note(&another, BlockParent::Block(first)).await;
                name(&another, first, &[moved]).await;
                name(&another, second, &[]).await;
                name(&another, top, &[first, second]).await;
                let mut open = Meddling {
                    modules: &mut replicas.modules,
                    after,
                    misread: false,
                    change: Some(Box::pin(async {
                        if let Some(into) = into {
                            let (into, named) = match into {
                                0 => (top, vec![first, second, moved]),
                                _ => (second, vec![moved]),
                            };
                            name(&another, into, &named).await;
                            let place = BlockParent::Block(into);
                            another.set_parent(moved, place).await.expect("it is moved");
                            name(&another, first, &[]).await;
                        } else {
                            let added = note(&another, BlockParent::Block(second)).await;
                            name(&another, second, &[added]).await;
                        }
                    })),
                };
                let collected = collect(&peer, top, |_| false, For::Copy, &mut open).await;
                meddled = open.change.is_none();
                let Collected { blocks, unseen } = collected.expect("it is collected");
                assert!(!unseen);
                let ids: Vec<Uuid> = blocks.iter().map(|block| block.id).collect();
                assert!(ids.contains(&moved), "into {into:?}, after {after}");
                for block in &blocks {
                    let named = block.references.iter();
                    assert!(
                        named.clone().all(|named| ids.contains(named)),
                        "into {into:?}, after {after}: it links to the original"
                    );
                    if let Some(parent) = block.parent {
                        assert!(
                            blocks[parent].references.contains(&block.id),
                            "into {into:?}, after {after}: it would lie in the trash"
                        );
                    }
                }
                after += 1;
            }
            assert!(after > 8, "it was meddled with throughout: {after}");
        }
    });
}
