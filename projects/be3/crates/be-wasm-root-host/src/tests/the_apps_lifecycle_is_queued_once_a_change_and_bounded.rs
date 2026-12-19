use be_wasm_host_types::Lifecycle::{Background, Foreground, Hurried};

/// What happens to the app waits for the root in order: the same change twice in a row is told
/// once, every change between two of a kind gets through, and past `MAX_LIFECYCLE` the oldest
/// go.
#[test]
fn the_apps_lifecycle_is_queued_once_a_change_and_bounded() {
    let mut queue = Vec::new();
    for change in [Foreground, Foreground, Background, Foreground] {
        crate::queue_lifecycle(&mut queue, change);
    }
    assert_eq!(queue, [Foreground, Background, Foreground]);

    queue.clear();
    for at in 0..crate::MAX_LIFECYCLE + 2 {
        crate::queue_lifecycle(&mut queue, [Background, Hurried][at % 2]);
    }
    assert_eq!(queue.len(), crate::MAX_LIFECYCLE);
    assert_eq!(queue.last(), Some(&Hurried), "the newest kept");
}
