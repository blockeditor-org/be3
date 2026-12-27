use super::*;

/// The key of a block this device holds itself comes while the load that lacked it is still
/// answered: nothing says then that it is locked, and it reads again rather than have a blank
/// written over it.
#[test]
fn a_held_block_locked_as_it_loads_reads_once_its_key_comes_and_is_not_reset() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = block(&peer).await;
        let saved = peer.save(block, &base(), None).await;
        let Ok(be_block_client::Saved::Published(head)) = saved else {
            panic!("the head reached the server: {saved:?}");
        };
        replicas.failing_loads = Some(|| ClientError::Locked(Uuid::nil()));
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        pump_until(&peer, &shared, &mut replicas, "asked to load", |_| {
            shared.lock().unwrap().locked.contains(&block)
        })
        .await;
        replicas.failing_loads = None;
        assert!(replicas.unlock((&peer, &shared)).await.is_empty());
        pump_until(&peer, &shared, &mut replicas, "loaded", |replicas| {
            (replicas.status(block)).is_some_and(|status| status.undo.is_some())
        })
        .await;
        let now = peer.remote_head(block).await.expect("the server answers");
        assert_eq!(now, Some(head), "a blank was written over the block");
    });
}
