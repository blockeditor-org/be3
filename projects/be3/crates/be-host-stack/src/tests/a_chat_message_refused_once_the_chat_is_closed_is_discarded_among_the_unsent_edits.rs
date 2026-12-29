use super::*;

/// A message the server refused once its chat is closed is among the unsent edits, where it is
/// discarded: the chat may no longer open.
#[test]
fn a_chat_message_refused_once_the_chat_is_closed_is_discarded_among_the_unsent_edits() {
    let harness = Harness::relayed();
    let (chat, editor, _) = said_as_made_a_viewer(&harness);
    drop(editor);
    close(chat);
    wait_until("closed the chat", |held| !held.blocks.contains_key(&chat));
    harness.relay().offline(false);
    retry_now();
    wait_until("told the message was refused", |held| {
        held.sync_error.is_some()
    });
    wait_until("heard it may not write there now", |held| {
        held.unsent.iter().all(|unsent| !unsent.may_be_sent())
    });
    let listed = crate::unsent();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].block, chat);
    assert_eq!(listed[0].aside, Some(be_block_client::Unsendable::Entries));
    assert_eq!(listed[0].entries, 1);

    // Open, the chat shows it too, and hears that it is gone.
    let mut editor = Editor::<be_type_chat::ChatContent>::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);
    editor.until("shows the message as not sent", |editor| {
        editor.mirror.refused().count() == 1
    });
    crate::discard_unsent(chat);
    editor.until("let it go", |editor| editor.mirror.refused().count() == 0);
    drop(editor);
    close(chat);
    wait_until("lists and tells nothing more", |held| {
        !held.blocks.contains_key(&chat) && held.unsent.is_empty() && held.sync_error.is_none()
    });
}
