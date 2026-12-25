use super::*;

/// A chat read before shows what this device kept of it though the server says nothing, and what
/// was appended meanwhile once it does. Of one never read, offline, its editor hears that its
/// messages cannot be read, with what this device has yet to send, rather than that it holds none;
/// reconnected, it hears them, or that there are none, unasked.
#[test]
fn a_chat_opens_with_what_the_device_kept_and_says_when_it_kept_nothing() {
    let harness = Harness::relayed();
    harness.connect();
    let [read, unread, empty] = [(); 3].map(|()| made_chat());
    let other = Device::past_the_relay(&harness);
    other.say(read, ["before".to_owned()]);
    let mut editor = opened_chat(read);
    editor.until("read the message", |editor| editor.messages() == ["before"]);
    drop(editor);

    harness.relay().stall();
    other.say(read, ["meanwhile".to_owned()]);
    let mut editor = opened_chat(read);
    editor.until("shows what the device kept", |editor| {
        editor.messages() == ["before"]
    });

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    other.say(unread, ["never read here".to_owned()]);
    let (mut never, mut none) = (opened_chat(unread), opened_chat(empty));
    for editor in [&mut never, &mut none] {
        editor.until("heard that it cannot be read", |editor| {
            editor.mirror.log_unread()
        });
        assert_eq!(editor.mirror.log_size(), None);
    }
    let (_, kept) = never
        .mirror
        .append(chat_message("typed here"), Default::default());
    never.send(kept);
    let mut again = opened_chat(unread);
    again.until("shows what waits for the server", |editor| {
        editor.mirror.log_unread() && editor.kept() == ["typed here"]
    });

    harness.relay().offline(false);
    retry_now();
    wait_until("reconnected", |shared| shared.connected);
    editor.until("heard what it missed", |editor| {
        editor.messages() == ["before", "meanwhile"]
    });
    never.until("heard the messages", |editor| {
        editor.messages() == ["never read here", "typed here"]
    });
    none.until("heard that there are none", |editor| {
        editor.mirror.log_size() == Some(0)
    });
    assert!(!never.mirror.log_unread() && !none.mirror.log_unread());
}
