use super::*;

/// A message kept offline that the server refuses once its chat is closed shows in no app, so the
/// stack tells of it, until the chat is open, whose app offers to send it again or let it go.
#[test]
fn a_chat_message_refused_once_the_chat_is_closed_is_told_until_it_is_let_go() {
    let harness = Harness::relayed();
    let (chat, editor, _) = said_as_made_a_viewer(&harness);
    drop(editor);
    close(chat);
    wait_until("closed the chat", |held| !held.blocks.contains_key(&chat));

    harness.relay().offline(false);
    retry_now();
    let told = |held: &Shared| {
        let error = held.sync_error.as_ref();
        error.is_some_and(|error| error.contains("was not sent"))
    };
    wait_until("told the message was refused", |held| {
        held.connected && held.waiting == 0 && !held.draining && told(held)
    });
    flush_and_send();
    assert!(with_shared(told).expect("the stack is running"));

    let mut editor = Editor::<be_type_chat::ChatContent>::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);
    editor.until("shows the message as not sent", |editor| {
        editor.mirror.refused().count() == 1
    });
    wait_until("leaves it to the chat", |held| held.sync_error.is_none());
    let (id, ..) = editor.mirror.refused().next().unwrap();
    let let_go = editor.mirror.dismiss_refused(id).expect("it is kept");
    editor.send(let_go);
    editor.until("let it go", |editor| editor.mirror.refused().count() == 0);
    drop(editor);
    close(chat);
    wait_until("closed the chat again", |held| {
        !held.blocks.contains_key(&chat)
    });
    flush_and_send();
    assert!(!with_shared(told).expect("the stack is running"));
}
