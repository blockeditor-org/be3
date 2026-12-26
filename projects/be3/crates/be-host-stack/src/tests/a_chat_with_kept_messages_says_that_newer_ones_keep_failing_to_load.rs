use super::*;

/// The server's store fails as a chat this device kept messages of is opened: once reading what is
/// past them failed again, its editor hears that newer ones cannot be read, and that they can once
/// they were, though there were none.
#[test]
fn a_chat_with_kept_messages_says_that_newer_ones_keep_failing_to_load() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    wait_until("connected", |shared| shared.connected && !shared.arriving);
    let chat = made_chat();
    let other = Device::past_the_relay(&harness);
    other.say(chat, ["before".to_owned()]);
    let mut editor = opened_chat(chat);
    editor.until("read the message", |editor| editor.messages() == ["before"]);
    drop(editor);

    harness.rename_table("block_logs", "lost_logs");
    let mut editor = opened_chat(chat);
    editor.until("shows what the device kept", |editor| {
        editor.messages() == ["before"]
    });
    let due = until_tried_again(
        &harness,
        "the read is to be made again",
        Duration::from_secs(5),
    );
    assert!(!editor.mirror.log_unread(), "it may have failed in passing");
    harness.clock.advance(due);
    editor.until("heard that newer ones cannot be read", |editor| {
        editor.mirror.log_unread()
    });
    assert_eq!(editor.messages(), ["before"]);

    harness.rename_table("lost_logs", "block_logs");
    let due = until_tried_again(
        &harness,
        "the read is to be made once more",
        Duration::from_secs(10),
    );
    harness.clock.advance(due);
    editor.until("heard that they were read", |editor| {
        !editor.mirror.log_unread()
    });
    assert_eq!(editor.messages(), ["before"]);
}
