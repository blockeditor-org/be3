use super::*;

use be_block_content::{BlockMove, DeletedFrom, LiveEdit, MovedBlock};
use be_sdk_type_guest::editor::Gesture;
use be_type_text::{TextBlock, TextContent};

/// An editor in a checkout that writes its part of a move of blocks names them, and the
/// containers, by the local ids it hears: the step the replica keeps, which an undo has the host
/// act on, names the real ones.
#[test]
fn a_move_an_editor_in_a_checkout_begins_names_the_real_blocks() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let local = Uuid::new_v4();
    let (_, copy, elsewhere) = checked_out(local);
    let text = TextContent::CONTENT_TYPE;
    let mut editor = Editor::open(copy, text);
    let named = |block: Uuid| BlockMove {
        id: Uuid::from_u128(1),
        blocks: vec![MovedBlock {
            block,
            parent: Some(DeletedFrom::Block(block)),
        }],
        from: Some(elsewhere),
        to: Some(block),
    };
    let write =
        TextBlock::insert(&TextContent::default(), 1, 0, b"moved here").expect("it is written");
    let gesture = |gesture| FromEditor::Gesture { id: 1, gesture };
    for message in [
        FromEditor::Resend,
        gesture(Gesture::BeginMove(named(local))),
        FromEditor::Operate {
            gesture: Some(1),
            operation: TextContent::encode_operation(&write),
        },
        gesture(Gesture::Commit),
    ] {
        editor.to_replica(copy, text, &message);
    }
    editor.until("the text is written", |_| {
        be_host_stack::content(copy)
            .and_then(|content| TextContent::decode(content.bytes()).ok())
            .is_some_and(|content| TextBlock::text(&content) == "moved here")
    });

    let undone = be_host_stack::undo(copy);
    editor.until("the undo is answered", |_| undone.answer().is_some());
    assert_eq!(undone.answer(), Some(Some(named(copy))));
}
