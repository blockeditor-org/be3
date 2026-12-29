use super::*;

/// A message the server refused once its chat is closed is told once, as nothing shows it then: the
/// chat shows it as it opens, and lets go of it.
#[test]
fn a_chat_message_refused_once_the_chat_is_closed_is_told_once_and_kept_for_the_chat() {
    let harness = Harness::relayed();
    let (chat, editor, _) = said_as_made_a_viewer(&harness);
    drop(editor);
    close(chat);
    wait_until("closed the chat", |held| !held.blocks.contains_key(&chat));

    harness.relay().offline(false);
    retry_now();
    let told = noticed("among the unsent edits");
    flush_and_send();

    let mut editor = Editor::<be_type_chat::ChatContent>::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);
    editor.until("shows the message as not sent", |editor| {
        editor.mirror.refused().count() == 1
    });
    let (id, ..) = editor.mirror.refused().next().unwrap();
    let let_go = editor.mirror.dismiss_refused(id).expect("it is kept");
    editor.send(let_go);
    editor.until("let it go", |editor| editor.mirror.refused().count() == 0);
    drop(editor);
    close(chat);
    wait_until("closed the chat again, with nothing unsent", |held| {
        !held.blocks.contains_key(&chat) && held.unsent.is_empty()
    });
    assert_eq!(notices_about("among the unsent edits"), [told]);
}
