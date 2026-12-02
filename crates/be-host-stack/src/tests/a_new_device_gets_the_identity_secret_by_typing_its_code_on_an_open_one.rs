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
    approve_pairing(request.from, be_block_keys::pairing_code(), |_| {});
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
