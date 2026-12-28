use super::*;

use be_block_content::LiveEdit;
use be_sdk_api::blocks::BlockHistory;
use be_type_checklist::{Checklist, ChecklistContent};

fn histories(told: &[BlockValue]) -> Vec<BlockHistory> {
    told.iter()
        .map(|value| match value {
            BlockValue::History(history) => history.clone(),
            other => panic!("not a history: {other:?}"),
        })
        .collect()
}

/// An editor watching a block's history is told it, of a block not held yet as nothing to undo,
/// and again once another editor's edit can be undone.
#[test]
fn an_editor_watching_a_blocks_history_is_told_when_it_changes() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = made(ChecklistContent::CONTENT_TYPE);
    let mut editor = Editor::open(Uuid::nil(), Uuid::nil());
    let told = editor.watch(BlockSubject::History(block.into_bytes()));
    let nothing = BlockHistory {
        head: None,
        can_undo: false,
        can_redo: false,
        ..Default::default()
    };
    editor.until("the history", |_| !told.borrow().is_empty());
    assert_eq!(histories(&told.take()), [nothing.clone()]);
    editor.step();
    assert!(told.borrow().is_empty(), "nothing changed since");

    be_host_stack::open(block, ChecklistContent::CONTENT_TYPE);
    // As another editor edits: the host's own edits (`operate`) are no one's to undo.
    let other = editor.instance.0 + 1;
    be_host_stack::attach(block, ChecklistContent::CONTENT_TYPE, other, true);
    be_host_stack::from_editor(
        block,
        other,
        "be3.checklist",
        &FromEditor::Operate {
            gesture: None,
            operation: ChecklistContent::encode_operation(&Checklist::add("Standup").1),
        }
        .encode(),
    );
    be_host_stack::wait_until("can undo the edit", |shared| {
        shared
            .histories
            .get(&block)
            .is_some_and(|history| history.can_undo)
            .then_some(())
    });

    editor.until("the history that can undo", |_| {
        histories(&told.borrow())
            .iter()
            .any(|history| history.can_undo)
    });
    assert_eq!(
        histories(&told.take()).last(),
        Some(&BlockHistory {
            head: be_host_stack::node(block)
                .and_then(|node| node.head)
                .map(|head| *head.hash().as_bytes()),
            can_undo: true,
            ..nothing
        })
    );
}
