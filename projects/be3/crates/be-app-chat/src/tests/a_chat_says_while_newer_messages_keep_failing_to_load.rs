use super::*;

/// While the server cannot read what is past the messages a chat shows, it says so after them.
#[test]
fn a_chat_says_while_newer_messages_keep_failing_to_load() {
    const UNREAD: &str = "New messages can't be loaded now";
    let mut chat = Harness::new(&[(ROSA, "Are you on the train yet?")]);
    let store = chat.editor.store();
    assert!(!chat.says(UNREAD));
    store.log_stays_unread();
    chat.run();
    assert!(chat.says(UNREAD));
    chat.snapshot("a_chat_whose_newer_messages_cannot_be_loaded_says_so");
    store.refuse_log_reads(false);
    chat.run();
    assert!(!chat.says(UNREAD));
}
