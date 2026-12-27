use super::*;

/// What no version of the app opens is written over with a blank by the block's owner.
#[test]
fn a_head_that_does_not_open_is_reset() {
    with_test_types(|peer, shared, mut replicas| async move {
        let (_, unreadable) =
            opened_on_a_spoiled_head((&peer, &shared), &mut replicas, |store, [_, chunk]| {
                damage(store, chunk);
            })
            .await;
        assert_eq!(unreadable, None, "a blank was written over the block");
    });
}
