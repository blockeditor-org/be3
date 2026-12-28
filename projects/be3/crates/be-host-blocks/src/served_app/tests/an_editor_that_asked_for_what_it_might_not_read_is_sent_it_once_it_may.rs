use super::*;

use be_block_graph::Access;
use be_type_example_counter::CounterContent;

/// An editor asks for its content once, as it says where its person is, and waits for the answer:
/// asked while the account may not read the block, it is answered as the access comes back.
#[test]
fn an_editor_that_asked_for_what_it_might_not_read_is_sent_it_once_it_may() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (block, _) = saved_counter();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    be_host_stack::set_access_seen(block, Access::KnowExists);
    editor.step();
    for message in [
        FromEditor::Resend,
        FromEditor::ShowPresence {
            kind: Uuid::from_u128(1),
            value: Some(vec![1]),
        },
    ] {
        editor.to_replica(block, CounterContent::CONTENT_TYPE, &message);
    }
    assert!(
        editor.replicas[&block].1.borrow().is_empty(),
        "nothing is sent of a block the account may not read"
    );

    be_host_stack::set_access_seen(block, Access::Manage);
    let snapshot = |sent: &[ToEditor]| {
        sent.iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    };
    let sent = editor.from_replica_until(block, snapshot);
    assert!(snapshot(&sent));
}
