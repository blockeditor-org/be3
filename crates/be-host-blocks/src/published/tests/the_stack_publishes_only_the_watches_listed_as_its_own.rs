use super::*;

/// The stack publishes only the watches listed as its own: one it is not would reach the
/// instance's editors from the host in place of the instance's.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "belongs in STACK_OWNED")]
fn the_stack_publishes_only_the_watches_listed_as_its_own() {
    publish_stack::<be_sdk_api::EpaperWatch>(&true);
}
