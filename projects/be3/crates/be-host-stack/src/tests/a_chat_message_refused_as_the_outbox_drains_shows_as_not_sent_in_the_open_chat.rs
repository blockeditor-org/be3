use super::*;

/// A message kept offline that the server refuses as the outbox drains, its author demoted to
/// viewer meanwhile, reaches the open chat as not sent: the drain's refusal is pushed to the
/// block's replica (`Replicas::not_appended`, `replica.refused`), which tells its editors.
#[test]
fn a_chat_message_refused_as_the_outbox_drains_shows_as_not_sent_in_the_open_chat() {
    let harness = Harness::relayed();
    let (_, mut editor, message) = said_as_made_a_viewer(&harness);

    harness.relay().offline(false);
    retry_now();
    editor.until("shows the message as not sent", |editor| {
        editor.kept().is_empty() && editor.mirror.refused().count() == 1
    });
    let (_, bytes, why) = editor.mirror.refused().next().unwrap();
    assert_eq!(be_type_chat::ChatEntry::decode(bytes), Some(message));
    assert!(!why.is_empty(), "it says why");
}
