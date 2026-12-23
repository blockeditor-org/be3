use super::*;
use be_block_content::{BlockMetadata, ChildChange};
use be_block_graph::BlockParent;
use be_type_workspace::WorkspaceContent;

/// As after an import, whose blocks nothing shows: the mirror is asked for each to place it, and
/// lets go of it once it is indexed.
#[test]
fn a_long_queue_the_mirror_does_not_hold_is_asked_for_a_block_at_most_twice() {
    const NOTES: usize = 150;
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(harness.directory.join("local"))
    };
    start(local());
    let folder = Uuid::now_v7();
    let named = || BlockMetadata::named("Orchard");
    let workspace = WorkspaceContent::CONTENT_TYPE;
    create(folder, workspace, BlockParent::Root, named(), None, false);
    wait_until("knew its type", |_| is_known(workspace));
    let notes: Vec<Uuid> = std::iter::repeat_with(Uuid::now_v7).take(NOTES).collect();
    for note in &notes {
        let parent = BlockParent::Block(folder);
        create(
            *note,
            CounterContent::CONTENT_TYPE,
            parent,
            named(),
            None,
            false,
        );
    }
    let last = ChildChange::Add(notes[NOTES - 1]);
    assert!(made(change_child(folder, workspace, last)));
    flush();
    crate::wait_until("indexed everything", |shared| {
        shared.search.indexed().then_some(())
    });
    stop_and_wait();

    start(local());
    wait_until("the stack runs again", |shared| {
        shared.local && shared.reached
    });
    with_shared_mut(|shared| shared.search.reread(notes));
    retry_now();
    crate::wait_until("indexed it again", |shared| {
        shared.search.indexed().then_some(())
    });
    let (asked, unplaceable) =
        with_shared(|shared| (shared.search.asked_to_place, shared.search.unplaceable))
            .expect("the stack is running");
    assert_eq!(unplaceable, 0, "a note was not placed");
    assert!(
        (NOTES..=2 * NOTES).contains(&asked),
        "the mirror was asked {asked} times to place {NOTES} blocks"
    );
}
