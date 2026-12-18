use super::*;

use be_type_example_counter::CounterContent;

/// An editor that makes a later replica of a block it holds sends its frames to the later one;
/// once it lets go of that, the earlier one resumes, hearing a snapshot first.
#[test]
fn an_earlier_replica_of_a_block_resumes_from_a_snapshot() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    let block_type = CounterContent::CONTENT_TYPE;
    let mut editor = Editor::open(block, block_type);
    editor.to_replica(block, block_type, &FromEditor::Resend);
    be_host_stack::wait_until("held the block", |shared| {
        shared.blocks.contains_key(&block).then_some(())
    });
    let sent = editor.from_replica_until(block, |sent| !sent.is_empty());
    assert!(!sent.is_empty());
    let held = |editor: &Editor| {
        editor.forwarded.serving.blocks[&editor.instance]
            .held
            .replica(block)
    };
    let earlier = held(&editor).expect("the earlier replica is held");

    let (later, _) = editor.replica_again(block, block_type);
    let now = held(&editor).expect("a replica is held");
    assert_ne!(now, earlier, "frames go to the later replica");
    editor.app.enter(|| drop(later));
    editor.step();
    assert_eq!(held(&editor), Some(earlier));
    let resumed = editor.from_replica_until(block, |sent| !sent.is_empty());
    assert!(
        matches!(resumed.first(), Some(ToEditor::Snapshot(_))),
        "the earlier replica hears a snapshot first: {resumed:?}"
    );
}
