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
    // Written now, what the device keeps sets no timer below.
    assert_eq!(flush(), 0);
    let mut wait = Duration::from_secs(5);
    let due = harness.clock.now() + wait;
    wait_until("the read is to be made again", |shared| {
        shared.parked == Some(Some(due))
    });
    assert!(!editor.mirror.log_unread(), "it may have failed in passing");
    harness.clock.advance(wait);
    editor.until("heard that newer ones cannot be read", |editor| {
        editor.mirror.log_unread()
    });
    assert_eq!(editor.messages(), ["before"]);

    harness.rename_table("lost_logs", "block_logs");
    wait *= 2;
    let due = harness.clock.now() + wait;
    wait_until("the read is to be made once more", |shared| {
        shared.parked == Some(Some(due))
    });
    harness.clock.advance(wait);
    editor.until("heard that they were read", |editor| {
        !editor.mirror.log_unread()
    });
    assert_eq!(editor.messages(), ["before"]);
}
