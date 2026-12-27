use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// A replica that loaded goes on with what it holds while the server is too busy to give it the
/// next head: its module asks again, and nothing opens it anew nor tells its editors it failed.
#[test]
fn a_load_a_loaded_replica_is_refused_leaves_it_open_as_it_is() {
    let clock = be_block_client::Clock::manual();
    with_another_device_on(
        clock.clone(),
        |peer, another, shared, mut replicas| async move {
            let block = block(&peer).await;
            let saved = peer.save(block, &base(), None).await;
            let Ok(be_block_client::Saved::Published(head)) = saved else {
                panic!("the head reached the server: {saved:?}");
            };
            replicas
                .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
                .await
                .expect("the block opens");
            step_until_replicas(&peer, &shared, &mut replicas, "loaded", |replicas, _| {
                (replicas.status(block)).is_some_and(|status| status.undo.is_some())
            })
            .await;
            let openings = replicas.openings.len();
            static REFUSED: AtomicUsize = AtomicUsize::new(0);
            replicas.failing_loads = Some(|| {
                REFUSED.fetch_add(1, Ordering::Relaxed);
                ClientError::Refused(be_block_protocol::ErrorCode::SlowDown, "a test".into())
            });
            let mut content = base();
            content.set(0, "changed");
            let saved = another.save(block, &content, Some(head)).await;
            let Ok(be_block_client::Saved::Published(next)) = saved else {
                panic!("the other device's save reached the server: {saved:?}");
            };
            replicas.heard_head((&peer, &shared), block, next);
            for refused in 1..=4 {
                step_until_replicas(&peer, &shared, &mut replicas, "refused", |_, _| {
                    REFUSED.load(Ordering::Relaxed) >= refused
                })
                .await;
                clock.advance(std::time::Duration::from_secs(60));
            }
            assert!(!replicas.not_yet(block));
            assert_eq!(replicas.loads_at(), None);
            assert_eq!(replicas.openings.len(), openings);
            let status = replicas.status(block).expect("it is open");
            assert!(status.undo.is_some() && status.unreadable.is_none());
        },
    );
}
