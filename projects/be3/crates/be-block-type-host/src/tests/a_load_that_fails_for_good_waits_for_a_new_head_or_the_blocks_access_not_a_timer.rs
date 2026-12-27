use super::*;

/// A refusal does not pass with time, so an idle device does not wake for it. The block opens again
/// at once when its head moves on, told while the load was still on its way too, or once the
/// account has the block back.
#[test]
fn a_load_that_fails_for_good_waits_for_a_new_head_or_the_blocks_access_not_a_timer() {
    enum Then {
        NewHead,
        NewHeadWhileLoading,
        AccessBack,
    }
    with_another_device(|peer, another, shared, mut replicas| async move {
        for then in [Then::NewHead, Then::NewHeadWhileLoading, Then::AccessBack] {
            let block = block(&peer).await;
            let saved = peer.save(block, &base(), None).await;
            let Ok(be_block_client::Saved::Published(head)) = saved else {
                panic!("the head reached the server: {saved:?}");
            };
            replicas.failing_loads = Some(lost_access);
            replicas.loads_held.send_replace(true);
            replicas
                .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
                .await
                .expect("the block opens");
            pump_until(&peer, &shared, &mut replicas, "asked to load", |replicas| {
                replicas.loads_held.receiver_count() > 0
            })
            .await;
            replicas.failing_loads = None;

            let next = async |text: &str| {
                let mut content = base();
                content.set(0, text);
                match another.save(block, &content, Some(head)).await {
                    Ok(be_block_client::Saved::Published(head)) => head,
                    saved => panic!("the other device's save reached the server: {saved:?}"),
                }
            };
            if matches!(then, Then::NewHeadWhileLoading) {
                replicas.heard_head((&peer, &shared), block, next("next").await);
            }
            replicas.loads_held.send_replace(false);
            if !matches!(then, Then::NewHeadWhileLoading) {
                pump_until(&peer, &shared, &mut replicas, "refused", |replicas| {
                    replicas.not_yet(block)
                })
                .await;
                assert_eq!(replicas.loads_at(), None);
            }
            match then {
                Then::NewHead => {
                    replicas.heard_head((&peer, &shared), block, next("next").await);
                    assert!(!replicas.not_yet(block));
                }
                Then::NewHeadWhileLoading => {}
                Then::AccessBack => {
                    let summary = peer.known_summary(block).expect("the block is known");
                    learn_access(&peer, &summary, be_block_graph::Access::None).await;
                    replicas.created((&peer, &shared));
                    assert!(replicas.not_yet(block));
                    learn_access(&peer, &summary, summary.access).await;
                    replicas.created((&peer, &shared));
                    assert!(!replicas.not_yet(block));
                }
            }
            pump_until(&peer, &shared, &mut replicas, "loaded", |replicas| {
                (replicas.status(block)).is_some_and(|status| status.undo.is_some())
            })
            .await;
        }
    });
}
