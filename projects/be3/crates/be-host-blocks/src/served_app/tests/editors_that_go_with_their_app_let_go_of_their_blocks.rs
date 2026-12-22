use super::*;

use be_type_example_counter::CounterContent;

/// Editors that go with their app (the root lets go of its instance) are each closed first
/// (`close_all`), and detach as closing each would: the replica keeps no editor that is gone, so
/// the block, wanted by nothing else, closes and the stack holds it no longer.
#[test]
fn editors_that_go_with_their_app_let_go_of_their_blocks() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    // Two editors of the block: closing only one would leave it open for the other.
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    editor.to_replica(block, CounterContent::CONTENT_TYPE, &FromEditor::Resend);
    editor.from_replica_until(block, |sent| {
        sent.iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    });
    let other = editor.open_another(block, CounterContent::CONTENT_TYPE);
    // The other editor holds the block too, through a replica of its own.
    editor.instance = other;
    let (held, sent) = editor.replica_again(block, CounterContent::CONTENT_TYPE);
    editor.app.enter(|| {
        let resend = held.send(be_sdk_type_api::encode_frame(&FromEditor::Resend));
        spawn(async move {
            let _ = resend.await;
        });
    });
    loop {
        editor.step();
        if sent
            .borrow()
            .iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
        {
            break;
        }
        be_host_stack::wait_for_frames("the other editor's content", other.0);
    }
    be_host_stack::wait_until(
        "the editor's block held, in step with the server",
        |shared| {
            (shared.blocks.contains_key(&block)
                && shared.busy(true).is_empty()
                && shared.unsynced().is_empty())
            .then_some(())
        },
    );

    editor.served.close_all();

    be_host_stack::wait_until("the block let go of", |shared| {
        (!shared.blocks.contains_key(&block)).then_some(())
    });
}
