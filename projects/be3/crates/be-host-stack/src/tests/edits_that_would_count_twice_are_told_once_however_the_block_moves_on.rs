use be_block_type_host::Host as _;

use super::*;

/// Others go on saving a block whose edits here cannot be combined with theirs: the person is told
/// once, until the block's replica says that they are.
#[test]
fn edits_that_would_count_twice_are_told_once_however_the_block_moves_on() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    flush_and_send();
    let shared = stack()
        .lock()
        .unwrap()
        .as_ref()
        .map(|stack| std::sync::Arc::clone(&stack.shared))
        .expect("the stack runs");
    let head = with_shared(|held| held.graph.get(block).and_then(|node| node.head)).flatten();
    let says = |uncombined| {
        let status = be_sdk_type_api::Status {
            head,
            uncombined,
            undo: Some(be_sdk_type_api::UndoState {
                can_undo: true,
                can_redo: false,
                restarted_at: None,
                lost_edits: None,
            }),
            ..Default::default()
        };
        crate::worker::Shared::status(&shared, block, &status, false);
    };
    says(true);
    noticed("counting some edits twice");
    be_host_base::notices::clear();

    // As the server's head moves past the one it was found on.
    let kept = (block, crate::worker::Kept::Twice);
    with_shared_mut(|held| {
        let back = held.kept_back.get_mut(&kept).expect("it is kept back");
        back.head = Some(be_block_commit::CommitId::from_hash(
            be_lib_parts::Hash::of(b"theirs"),
        ));
    });
    flush_and_send();
    says(true);
    flush();
    assert_eq!(notices_about(""), [""; 0], "told again");
    says(false);
    assert!(with_shared(|held| held.kept_back.is_empty()).unwrap());
}
