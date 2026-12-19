use super::*;

/// A watch the block stack publishes itself is published only through `publish_stack`, which
/// refuses any other: `publish` refuses each of them, so a host's copy never reaches the
/// stack's instance in place of its own.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "belongs in STACK_OWNED")]
fn the_stack_publishes_only_the_watches_listed_as_its_own() {
    let _turn = crate::panic_guard::loose_panics_in_turn();
    publish_stack::<be_sdk_api::EpaperWatch>(&true);
}
