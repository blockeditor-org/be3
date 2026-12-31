use super::*;

use be_sdk_type_api::Change;

use crate::modules::FAILURES_BEFORE_STOPPING;

/// Who changes a block waits for a closing replica of it to go (`Replicas::is_going`), but not for
/// one whose module stopped for good, which never goes.
#[test]
fn a_closing_block_of_a_stopped_module_refuses_a_change() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<Tally>(BlockParent::Root)
            .await
            .expect("the tally is made");
        let ctx = (&peer, &shared);
        replicas
            .open(ctx, block, Tally::CONTENT_TYPE, false)
            .await
            .expect("the block opens");
        assert!(!replicas.is_going(block), "nobody told it to close");
        replicas.close(block);
        assert!(replicas.is_going(block));
        for _ in 0..FAILURES_BEFORE_STOPPING {
            replicas.modules.restart_type(Tally::CONTENT_TYPE);
        }
        assert!(replicas.is_open(block), "it never closes");
        assert!(!replicas.is_going(block));
        let change = Change::Replace {
            bytes: Tally::default().encode(),
            restores: false,
        };
        assert!(!replicas.change(ctx, block, change).await);
    });
}
