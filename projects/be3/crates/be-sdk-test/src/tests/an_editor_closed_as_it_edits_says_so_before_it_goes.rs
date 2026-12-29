use super::*;

use be_sdk_beui::BlockCommand;

/// What an editor did since its last frame still reaches the host when it is closed then: the
/// app answers the close only after it, as the grant the editor is held by goes on that answer.
#[test]
fn an_editor_closed_as_it_edits_says_so_before_it_goes() {
    let (test, block) = undoable_editor();
    test.editor().undo(block);
    let mut closed = test.close();
    assert_eq!(closed.take_block_commands(), [(block, BlockCommand::Undo)]);
}
