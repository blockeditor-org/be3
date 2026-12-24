use super::*;

/// A chat shared with this account, its join still out when the connection goes, opens on what
/// this device holds, with no key of the chat here yet: what its editor appends is kept unsealed
/// (`Op::Unsealed`), sealed once the key comes, and the editor is told so at once: the message
/// shows as sending.
#[test]
fn a_message_written_after_a_late_join_is_cut_off_shows_as_sending() {
    let harness = Harness::relayed();
    let sharer = Someone::register(
        harness.server.directory(),
        &harness.url,
        "sharer@example.com",
        "Sharer",
    );
    let personal = harness.connect_personal();
    let code = made_link(None);
    let runtime = runtime();
    let peer = runtime.block_on(sharer.peer(&harness.url, personal));
    runtime
        .block_on(be_block_client::contacts::accept_link(
            &peer.connection(),
            &sharer.phrase.secret(),
            &sharer.me().card(),
            &code,
            be_block_client::contacts::Expected::Contact,
            &Default::default(),
        ))
        .expect("the sharer accepts the link");
    runtime
        .block_on(peer.refresh_contacts())
        .expect("the sharer lists its contacts");
    let public = peer
        .verified_identity(harness.account)
        .expect("the sharer verified this account through the link");
    let chat = runtime.block_on(async {
        let chat = peer
            .create::<be_type_chat::ChatContent>(be_block_graph::BlockParent::Root)
            .await
            .unwrap();
        peer.share(chat, harness.account, be_block_graph::Access::Edit, &public)
            .await
            .unwrap();
        chat
    });
    ask_for(vec![Query::Shared]);
    wait_until("listed the shared chat", |held| {
        held.graph
            .get(chat)
            .is_some_and(|node| node.access.can_edit())
    });

    // The server goes silent, so the chat's join is still out, and the connection goes before
    // the join answers: the chat opens on what this device holds, which holds no key of it yet.
    harness.relay().stall();
    harness.relay().hold_new(true);
    let mut editor = harness.attach_until_it_joins(chat);
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    editor.wait("was sent the chat", |_| true);
    let (_, read) = editor.mirror.read_log(Some(0), 100);
    editor.send(read);

    let message = be_type_chat::ChatEntry::Message {
        time: 0,
        body: "Written after the late join was cut off".to_owned(),
        reply_to: None,
        attachments: Vec::new(),
    };
    let (_, append) = editor.mirror.append(message.encode(), Default::default());
    editor.send(append);
    editor.until("shows the message as sending", |editor| {
        !editor.kept().is_empty()
    });
}
