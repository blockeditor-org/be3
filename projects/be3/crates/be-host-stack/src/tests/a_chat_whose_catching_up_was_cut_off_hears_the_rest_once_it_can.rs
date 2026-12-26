use super::*;

/// Reads of a log move the head this device kept to the log's end before its entries reached the
/// open chat: with the connection lost between, the chat hears the rest as it reconnects, whether
/// it stayed open or was opened again meanwhile, offline, when it shows what the device kept.
#[test]
fn a_chat_whose_catching_up_was_cut_off_hears_the_rest_once_it_can() {
    for reopened in [false, true] {
        let harness = Harness::relayed();
        harness.connect();
        let chat = made_chat();
        let other = Device::past_the_relay(&harness);
        other.say(chat, ["before".to_owned()]);
        let mut editor = opened_chat(chat);
        editor.until("read the message", |editor| editor.messages() == ["before"]);

        harness.relay().offline(true);
        wait_until("noticed the server was gone", |shared| !shared.connected);
        other.say(chat, (0..150).map(|n| format!("away {n}")));
        // What is read once the kept head is the log's end, as only the newest page is then.
        let newest = |method: be_wasm_ops::MethodId, args: &[u8]| {
            method == be_block_protocol::server::__args::SERVER_READ
                && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                    .is_some_and(|asked| {
                        matches!(
                            asked.query,
                            be_block_protocol::Query::BlockLog {
                                known: Some(151),
                                ..
                            }
                        )
                    })
        };
        let (cut, mut seen) = tokio::sync::watch::channel(false);
        harness
            .relay()
            .refuse(Some(std::sync::Arc::new(move |method, args| {
                let refused = newest(method, args);
                cut.send_if_modified(|cut| refused && !std::mem::replace(cut, true));
                refused
            })));
        harness.relay().offline(false);
        retry_now();
        runtime()
            .block_on(seen.wait_for(|cut| *cut))
            .expect("the relay runs");
        harness.relay().offline(true);
        wait_until("lost the server again", |shared| !shared.connected);
        assert_eq!(editor.messages(), ["before"]);
        if reopened {
            drop(editor);
            editor = opened_chat(chat);
            editor.until("shows what the device kept", |editor| {
                !editor.messages().is_empty()
            });
            assert!(!editor.mirror.log_unread());
        }

        harness.relay().refuse(None);
        harness.relay().offline(false);
        retry_now();
        editor.until("heard the last message", |editor| {
            editor
                .messages()
                .last()
                .is_some_and(|last| last == "away 149")
        });
    }
}
