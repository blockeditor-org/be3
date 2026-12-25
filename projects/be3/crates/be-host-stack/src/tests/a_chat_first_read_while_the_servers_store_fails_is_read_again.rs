use super::*;

/// The server's store fails as a chat is first read: it says that its messages can't be loaded, and
/// they are read again after a while with no reconnect.
#[test]
fn a_chat_first_read_while_the_servers_store_fails_is_read_again() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    wait_until("connected", |shared| shared.connected && !shared.arriving);
    let chat = made_chat();
    let other = Device::past_the_relay(&harness);
    other.say(chat, ["before".to_owned()]);
    harness.rename_table("block_logs", "lost_logs");
    let mut editor = opened_chat(chat);
    editor.until("heard that it cannot be read", |editor| {
        editor.mirror.log_unread()
    });
    let due = harness.clock.now() + Duration::from_secs(5);
    wait_until("the read is to be made again", |shared| {
        shared.parked == Some(Some(due))
    });
    assert_eq!(status().error, None, "nothing failed to send");
    harness.rename_table("lost_logs", "block_logs");
    harness.clock.advance(Duration::from_secs(5));
    editor.until("heard the message", |editor| {
        editor.messages() == ["before"]
    });
    assert!(status().connected);
}
