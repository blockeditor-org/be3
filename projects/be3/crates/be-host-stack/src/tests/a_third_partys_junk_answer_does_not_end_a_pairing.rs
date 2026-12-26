use super::a_new_device_gets_the_identity_secret_by_typing_its_code_on_an_open_one::{
    junk_answers, pair_in_background,
};
use super::*;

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
