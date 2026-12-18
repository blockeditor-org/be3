use super::*;

/// A watch the block stack publishes itself is published only through `publish_stack`, which
/// refuses any other: `publish` refuses each of them, so a host's copy never reaches the
/// stack's instance in place of its own.
#[test]
fn the_stack_publishes_its_own_watches() {
    publish_stack::<be_sdk_api::MutesWatch>(&None);
    assert!(
        published()
            .iter()
            .any(|(open, _)| *open == be_sdk_api::MutesWatch::OPEN)
    );
}
