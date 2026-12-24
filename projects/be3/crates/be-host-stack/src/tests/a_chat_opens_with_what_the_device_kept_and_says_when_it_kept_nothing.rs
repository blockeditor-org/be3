use super::*;
use be_type_chat::{ChatContent, ChatEntry};

fn said(body: &str) -> Vec<u8> {
    let entry = ChatEntry::Message {
        time: 0,
        body: body.to_owned(),
        reply_to: None,
        attachments: Vec::new(),
    };
    entry.encode()
}

/// An editor of `chat` that asked for its newest messages, as the chat's app does.
fn opened(chat: Uuid) -> Editor<ChatContent> {
    let mut editor = Editor::<ChatContent>::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(None, 100);
    editor.send(read);
    editor
}

/// A chat read before shows what this device kept of it though the server says nothing, and what
/// was appended meanwhile once it does. Of one never read, offline, its editor hears that its
/// messages cannot be read, with what this device has yet to send, rather than that it holds none;
/// reconnected, it hears them, or that there are none, unasked.
#[test]
fn a_chat_opens_with_what_the_device_kept_and_says_when_it_kept_nothing() {
    let harness = Harness::relayed();
    harness.connect();
    let [read, unread, empty] = [(); 3].map(|()| {
        let chat = Uuid::new_v4();
        create(
            chat,
            ChatContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named("Lunch"),
            Some(ChatContent::default().written()),
            false,
        );
        chat
    });
    flush_and_send();
    let other = Device::past_the_relay(&harness);
    let append = |chat, body: &str| {
        let peer = std::sync::Arc::clone(&other.peer.borrow());
        let said = said(body);
        let appended = peer.append(chat, "be3.chat", &said, Default::default());
        let appended = other.runtime.block_on(appended);
        assert!(matches!(
            appended,
            Ok(be_block_client::Appended::Logged { .. })
        ));
    };
    append(read, "before");
    let mut editor = opened(read);
    editor.until("read the message", |editor| editor.messages() == ["before"]);
    drop(editor);

    harness.relay().stall();
    append(read, "meanwhile");
    let mut editor = opened(read);
    editor.until("shows what the device kept", |editor| {
        editor.messages() == ["before"]
    });

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    append(unread, "never read here");
    let (mut never, mut none) = (opened(unread), opened(empty));
    for editor in [&mut never, &mut none] {
        editor.until("heard that it cannot be read", |editor| {
            editor.mirror.log_unread()
        });
        assert_eq!(editor.mirror.log_size(), None);
    }
    let (_, kept) = never.mirror.append(said("typed here"), Default::default());
    never.send(kept);
    let mut again = opened(unread);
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
