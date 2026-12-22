use super::*;

use be_block_content::LiveEdit;
use be_sdk_api::BlockCommand;
use be_type_example_counter::{Counter, CounterContent};

/// An editor of a revision preview, or of a block nested in one, changes nothing: not the
/// preview, not the block it is of, and nothing else, whatever call it makes.
#[test]
fn a_revision_preview_cannot_change_any_block() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let counter = CounterContent::CONTENT_TYPE;
    let (block, head) = saved_counter();
    let (child, _) = saved_counter();
    let mut holder = Editor::open(block, counter);
    let held = holder.preview(block, head);
    let preview = holder.previewed(&held);
    let nested = be_host_stack::revisions::alias(preview, child);
    let add = || FromEditor::Operate {
        gesture: None,
        operation: CounterContent::encode_operation(&Counter::add(99)),
    };

    for shown in [preview, nested] {
        let mut editor = Editor::open(shown, counter);
        editor.to_replica(shown, counter, &FromEditor::Resend);
        let sent = editor.from_replica_until(shown, |sent| !sent.is_empty());
        assert!(
            matches!(sent.first(), Some(ToEditor::Snapshot(_))),
            "it shows the revision: {sent:?}"
        );
        for target in [block, child, shown] {
            let id = target.into_bytes();
            editor.to_replica(target, counter, &FromEditor::Resend);
            editor.to_replica(target, counter, &add());
            let content = CounterContent::default().written();
            assert!(editor.denied(|| blocks::write_content(
                id,
                counter.into_bytes(),
                content,
                true
            )));
            for command in [BlockCommand::Undo, BlockCommand::Share, BlockCommand::Leave] {
                assert!(editor.denied(|| blocks::act(id, command)));
            }
            assert!(editor.denied(|| services::restore_revision(id, head)));
        }
        assert_eq!(
            editor.create(Uuid::now_v7(), BlockLocation::Root, Vec::new()),
            Some(Err(OpError::Denied))
        );
        assert!(editor.denied(|| blocks::create_block_of_file(
            Uuid::now_v7().into_bytes(),
            BlockLocation::Root,
            "notes.txt".to_owned(),
            Vec::new(),
        )));
        editor.close();
    }

    // What the stack does with an edit after theirs says theirs are taken in: none counted.
    for target in [block, child] {
        be_host_stack::operate(target, CounterContent::encode_operation(&Counter::add(1)));
    }
    be_host_stack::flush_and_send();
    for target in [block, child] {
        counted(target, 2);
    }
    assert!(be_host_stack::content(preview).is_some_and(|content| {
        CounterContent::decode(content.bytes()).is_ok_and(|shown| shown.root().value() == 1)
    }));
    holder.let_go(held);
}
