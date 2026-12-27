use std::time::Duration;

use super::*;

/// A move into a container whose type the stack does not know cannot ask it anything: it waits
/// `UNLISTED_WAIT` by the frame clock, then gives up, saying so, and the block goes back where it
/// was. A reorder in such a container gives up alike. What is under way names the containers it
/// waits on (`Transfers::blocks`), so a host keeps their types meanwhile.
#[test]
fn what_cannot_ask_a_containers_type_gives_up_after_a_while() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Unknown folder", BlockParent::Root);
    let note = block("Loose note", BlockParent::Root);
    let kept = block("Kept note", BlockParent::Block(folder));
    let mut transfers = Transfers::default();
    let mut host = Typed::default();
    let start = Duration::from_secs(100);

    transfers.queue_move(
        &mut host,
        Change::own(),
        note,
        Uuid::from_u128(0xa),
        SidebarDragSource::Root,
        folder,
        false,
    );
    transfers.queue_reorder(
        &mut host,
        Reordering {
            child: kept,
            parent: folder,
            after: None,
        },
        None,
    );
    assert!(
        transfers.blocks().any(|block| block == folder),
        "the container is named"
    );
    transfers.step_at(&mut host, start);
    transfers.step_at(&mut host, start + UNLISTED_WAIT - Duration::from_millis(1));
    assert!(!transfers.is_empty(), "they wait until the deadline");
    transfers.step_at(&mut host, start + UNLISTED_WAIT);
    assert!(transfers.is_empty(), "both gave up");
    assert!(refused("Unknown folder can't hold Loose note"));
    assert!(refused("Unknown folder can't move Kept note within it"));
    assert_eq!(
        be_host_stack::node(note).and_then(|node| node.parent),
        Some(BlockParent::Root),
        "back where it was"
    );
}
