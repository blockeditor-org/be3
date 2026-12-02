use super::*;

pub(super) fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts")
}

pub(super) fn pair_in_background(
    harness: &Harness,
    code: String,
) -> std::thread::JoinHandle<Result<[u8; 32], crate::accounts::AccountError>> {
    let (url, account) = (harness.url.clone(), harness.account);
    let token = runtime()
        .block_on(
            be_server::ServerStore::open(harness.server.directory())
                .unwrap()
                .issue_session(account),
        )
        .expect("the new device signs in");
    std::thread::spawn(move || {
        let (_cancel, cancelled) = tokio::sync::oneshot::channel::<()>();
        runtime().block_on(crate::accounts::pair(
            url,
            token,
            account,
            code,
            "test".to_owned(),
            Box::pin(async move {
                let _ = cancelled.await;
            }),
        ))
    })
}

/// Sends `count` answers to a pairing that no code opens, from a connection of the account
/// other than either device's, as a third party on the server path would.
pub(super) fn junk_answers(harness: &Harness, count: usize) {
    let token = runtime()
        .block_on(
            be_server::ServerStore::open(harness.server.directory())
                .unwrap()
                .issue_session(harness.account),
        )
        .expect("a third connection signs in");
    runtime().block_on(async {
        let connection = crate::accounts::authenticated(&harness.url, token)
            .await
            .expect("it connects");
        let (_, message) = be_block_keys::Pairing::start(&be_block_keys::pairing_code(), b"junk");
        for _ in 0..count {
            let payload = be_block_keys::PairingMessage::Reply {
                message: message.clone(),
                sealed: vec![7; 64],
            }
            .encode();
            be_block_client::ask(be_block_protocol::client::server::send(
                &connection,
                None,
                be_block_protocol::Target::Devices(None),
                payload,
            ))
            .await
            .expect("the answer is sent");
        }
    });
}

#[test]
fn a_new_device_gets_the_identity_secret_by_typing_its_code_on_an_open_one() {
    let harness = Harness::start();
    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });

    // A code typed wrong on the open device, or any answer that does not open, hands over
    // nothing and does not end the pairing: the new device asks again, and the right code
    // then pairs it.
    let code = be_block_keys::pairing_code();
    let paired = pair_in_background(&harness, code.clone());
    wait_until("heard the new device", |shared| !shared.pairing.is_empty());
    let request = pairing_requests().remove(0);
    assert_eq!(request.device, "test");
    // Once the worker has taken the wrong code, the request it answered is gone, so a request
    // listed after is the new device asking again, not the one just answered.
    let (told, answered) = std::sync::mpsc::channel();
    approve_pairing(request.from, be_block_keys::pairing_code(), move |result| {
        let _ = told.send(result);
    });
    answered
        .recv()
        .expect("the worker answered")
        .expect("the answer was sent");
    wait_until("heard the new device ask again", |shared| {
        !shared.pairing.is_empty()
    });
    assert!(!paired.is_finished(), "a wrong code ended the pairing");
    let again = pairing_requests().remove(0);
    approve_pairing(again.from, code.to_lowercase(), |_| {});
    let secret = paired.join().unwrap().expect("the right code pairs");
    assert_eq!(
        secret,
        harness.identity(),
        "the new device did not get the account's identity secret"
    );

    let keys = runtime()
        .block_on(crate::accounts::keys(
            harness.url.clone(),
            harness.token.clone(),
        ))
        .expect("the keys load");
    let mut state = crate::keys::KeyState::default();
    state.loaded(keys, None);
    assert!(state.needs_unlock(None));
    assert!(
        !state.needs_unlock(Some(secret)),
        "the paired secret does not match the account's recovery key"
    );
}
