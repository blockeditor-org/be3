use super::*;

use be_block_content::LiveEdit;
use be_block_graph::Access;
use be_sdk_api::{BlockCommand, Failure, VersionCommand};
use be_type_example_counter::{Counter, CounterContent};

/// An editor of a block the account may only view changes nothing of it, whatever call it
/// makes: not its content, what is defined of it, where it is or its history, nor what is
/// inside it.
#[test]
fn an_editor_at_view_changes_no_block() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let counter = CounterContent::CONTENT_TYPE;
    let ((viewed, _), (mine, _)) = (saved_counter(), saved_counter());
    be_host_stack::simulate_access(viewed, Some(Access::View));
    let parent = |block: Uuid| be_host_stack::node(block).and_then(|node| node.parent);
    let before = parent(viewed);
    let id = viewed.into_bytes();
    let inside = || BlockLocation::Block(id);
    let mut editor = Editor::open(viewed, counter);

    let content = CounterContent::default().written();
    for replace in [true, false] {
        let content = content.clone();
        assert!(
            editor.denied(|| blocks::write_content(id, counter.into_bytes(), content, replace)),
            "wrote its content, replacing it: {replace}"
        );
    }
    let define = BlockCommand::Define {
        key: Uuid::from_u128(5).into_bytes(),
        value: Some(b"mine".to_vec()),
    };
    let finish = BlockCommand::Version(VersionCommand::Finish {
        description: "mine".to_owned(),
    });
    let leave = BlockCommand::SetParent(BlockLocation::Block(mine.into_bytes()));
    for command in [define, finish, leave] {
        let shown = format!("{command:?}");
        assert!(editor.denied(|| blocks::act(id, command)), "{shown}");
    }
    let enter = BlockCommand::SetParent(inside());
    assert!(
        editor.denied(|| blocks::act(mine.into_bytes(), enter)),
        "moved a block into it"
    );
    let adopt = BlockCommand::Version(VersionCommand::Adopt { block_id: id });
    let mut own = Editor::open(mine, counter);
    assert!(
        own.denied(|| blocks::act(mine.into_bytes(), adopt)),
        "adopted it"
    );
    assert!(
        own.denied(|| blocks::act(mine.into_bytes(), BlockCommand::Reset)),
        "reset a block that reads"
    );

    assert_eq!(
        editor.create(Uuid::now_v7(), inside(), Vec::new()),
        Some(Err(OpError::Denied)),
        "made a block in it"
    );
    assert!(editor.denied(|| blocks::create_block_of_file(
        Uuid::now_v7().into_bytes(),
        inside(),
        "notes.txt".to_owned(),
        Vec::new(),
    )));
    let copied = editor.ask(|| services::copy_blocks(mine.into_bytes(), inside()));
    assert_eq!(
        copied.take(),
        Some(Ok(Err(Failure::Denied))),
        "copied into it"
    );
    let imported = editor.ask(|| services::import_blocks(inside()));
    assert_eq!(
        imported.take(),
        Some(Ok(Err(Failure::Denied))),
        "imported into it"
    );

    // Its replica is shown the content, and what it sends goes nowhere: once the account may
    // edit, the next edit is the only one counted.
    editor.to_replica(viewed, counter, &FromEditor::Resend);
    let sent = editor.from_replica_until(viewed, |sent| !sent.is_empty());
    assert!(
        matches!(sent.first(), Some(ToEditor::Snapshot(_))),
        "{sent:?}"
    );
    editor.to_replica(
        viewed,
        counter,
        &FromEditor::Operate {
            gesture: None,
            operation: CounterContent::encode_operation(&Counter::add(99)),
        },
    );
    be_host_stack::simulate_access(viewed, None);
    be_host_stack::operate(viewed, CounterContent::encode_operation(&Counter::add(1)));
    counted(viewed, 2);
    assert_eq!(parent(viewed), before);
}
