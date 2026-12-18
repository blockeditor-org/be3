use super::*;

/// A watch the block stack publishes itself is published only through `publish_stack`, which
/// refuses any other: `publish` refuses each of them, so a host's copy never reaches the
/// stack's instance in place of its own.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "is the block stack's to publish, through publish_stack")]
fn the_stacks_own_watches_are_not_published_by_the_host() {
    let _turn = crate::panic_guard::loose_panics_in_turn();
    publish::<be_sdk_api::MutesWatch>(&None);
}
