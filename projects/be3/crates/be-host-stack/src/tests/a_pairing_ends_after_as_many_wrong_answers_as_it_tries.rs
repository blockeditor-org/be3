use super::a_new_device_gets_the_identity_secret_by_typing_its_code_on_an_open_one::{
    junk_answers, pair_in_background,
};
use super::*;

/// Each answer that does not open is a guess at the code: after `PAIRING_ATTEMPTS` of them the
/// pairing ends, asking for a new code.
#[test]
fn a_pairing_ends_after_as_many_wrong_answers_as_it_tries() {
    let harness = Harness::start();
    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    let paired = pair_in_background(&harness, be_block_keys::pairing_code());
    wait_until("heard the new device", |shared| !shared.pairing.is_empty());
    junk_answers(&harness, crate::accounts::PAIRING_ATTEMPTS as usize);
    let error = paired.join().unwrap().expect_err("the pairing ended");
    assert!(
        error.message.contains("Try again with a new code"),
        "{}",
        error.message
    );
}
