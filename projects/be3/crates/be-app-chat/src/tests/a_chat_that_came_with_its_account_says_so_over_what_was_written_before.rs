use super::*;

/// What was written in a chat before its account was attached to another is history in the same
/// chat, which no export brought.
#[test]
fn a_chat_that_came_with_its_account_says_so_over_what_was_written_before() {
    let chat = Harness::new(&[]);
    let itself = chat.editor.editor().block_id();
    let bytes = message(MORNING, "Written on the train").encode();
    (chat.editor.store()).log_imported(None, ME, bytes, ME, (itself, 0));
    let mut chat = chat.reopened();
    chat.run();

    assert_eq!(
        chat.editor.label("chat.history"),
        "Added by You from an account on one device"
    );
    assert!(chat.row("history.0").contains("You"));
}
