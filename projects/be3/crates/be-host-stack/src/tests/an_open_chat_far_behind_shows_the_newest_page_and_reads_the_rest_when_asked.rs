use super::*;
use be_block_content::ChildChange;
use be_type_chat::{ChatContent, ChatEntry};
use be_type_workspace::WorkspaceContent;

/// While this device is away, another appends more messages to an open chat than a page of its log.
/// Reconnecting, the device follows the log (`Replicas::follow_logs`), and the open chat shows the
/// newest page beside what it showed; what lies between comes as it is paged back to, until it
/// holds every message, none lost.
#[test]
fn an_open_chat_far_behind_shows_the_newest_page_and_reads_the_rest_when_asked() {
    const PAST_A_PAGE: usize = be_server::log::MAX_PAGE_ENTRIES as usize + 5;
    let harness = Harness::relayed();
    harness.connect();
    let workspace = Uuid::new_v4();
    create(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Team"),
        None,
        false,
    );
    wait_until("knew the workspace's type", |_| {
        is_known(WorkspaceContent::CONTENT_TYPE)
    });
    let chat = Uuid::new_v4();
    create(
        chat,
        ChatContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(workspace),
        be_block_content::BlockMetadata::named("Lunch"),
        Some(ChatContent::default().written()),
        false,
    );
    assert!(made(change_child(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        ChildChange::Add(chat)
    )));
    flush_and_send();
    let mut editor = Editor::<ChatContent>::attach_as(chat, "be3.chat");
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);
    let said = |body: String| ChatEntry::Message {
        time: 0,
        body,
        reply_to: None,
        attachments: Vec::new(),
    };
    let (_, append) = editor
        .mirror
        .append(said("before".to_owned()).encode(), Default::default());
    editor.send(append);
    editor.until("heard the first message", |editor| {
        editor.messages().len() == 1
    });
    wait_until("sent it", |shared| shared.connected && shared.waiting == 0);

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let other = Device::past_the_relay(&harness);
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    other.runtime.block_on(async {
        for n in 0..PAST_A_PAGE {
            let appended = peer
                .append(
                    chat,
                    "be3.chat",
                    &said(format!("away {n}")).encode(),
                    Default::default(),
                )
                .await
                .expect("the other device appends");
            assert!(
                matches!(appended, be_block_client::Appended::Logged { .. }),
                "the server took message {n}: {appended:?}"
            );
        }
    });

    harness.relay().offline(false);
    retry_now();
    wait_until("reconnected", |shared| shared.connected);
    let last = format!("away {}", PAST_A_PAGE - 1);
    editor.until("heard the last message", |editor| {
        editor.messages().last() == Some(&last)
    });
    let messages = editor.messages();
    assert_eq!(messages.first().map(String::as_str), Some("before"));
    assert_eq!(messages.len(), 101, "what it showed, and the newest page");
    while let Some(gap) = editor.mirror.log_gaps().pop() {
        let from = gap.start.max(gap.end.saturating_sub(100));
        let (_, read) = editor.mirror.read_log(Some(from), 100);
        editor.send(read);
        editor.until("read what lies between", |editor| {
            let now = editor.mirror.log_gaps().pop();
            now.is_none_or(|now| now.end < gap.end)
        });
    }
    let every = (0..PAST_A_PAGE).map(|n| format!("away {n}"));
    let every: Vec<String> = std::iter::once("before".to_owned()).chain(every).collect();
    assert_eq!(editor.messages(), every);
}
