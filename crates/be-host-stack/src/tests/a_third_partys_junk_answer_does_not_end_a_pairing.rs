use super::a_new_device_gets_the_identity_secret_by_typing_its_code_on_an_open_one::{
    pair_in_background, runtime,
};
use super::*;

/// Sends `count` answers to a pairing that no code opens, from a connection of the account
/// other than either device's, as a third party on the server path would.
fn junk_answers(harness: &Harness, count: usize) {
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

/// A junk answer from a third party is one failed guess: the pairing goes on, and the real
/// answer still hands over the identity secret.
#[test]
fn a_third_partys_junk_answer_does_not_end_a_pairing() {
    let harness = Harness::start();
    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    let code = be_block_keys::pairing_code();
    let paired = pair_in_background(&harness, code.clone());
    wait_until("heard the new device", |shared| !shared.pairing.is_empty());
    junk_answers(&harness, 1);
    let request = pairing_requests().remove(0);
    approve_pairing(request.from, code, |_| {});
    let secret = paired.join().unwrap().expect("the real answer pairs");
    assert_eq!(secret, harness.identity());
}
