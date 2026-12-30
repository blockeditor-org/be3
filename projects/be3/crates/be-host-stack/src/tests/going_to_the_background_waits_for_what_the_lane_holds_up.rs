use super::*;

use be_block_graph::BlockParent;

/// A block made in a folder waits while the folder's sharing is asked of a silent server: until it
/// is on this device, the app is not told that it is (`backgrounded`).
#[test]
fn going_to_the_background_waits_for_what_the_lane_holds_up() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [folder, made] = [(); 2].map(|()| Uuid::new_v4());
    make(folder, be_type_workspace::FolderContent::CONTENT_TYPE);
    flush_and_send();

    harness.relay().hold_requests(true);
    crate::list_access(folder, |_| {});
    create(
        made,
        CounterContent::CONTENT_TYPE,
        BlockParent::Block(folder),
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    let kept = background();
    flush_while_silent();
    let holds = || {
        with_shared(|held| held.peer.as_ref().and_then(|peer| peer.known_summary(made)))
            .flatten()
            .is_some()
    };
    assert!(!kept() || holds(), "the app was told too early");

    harness.relay().hold_requests(false);
    wait_until("the device holds the block", |_| kept());
    assert!(holds());
}
