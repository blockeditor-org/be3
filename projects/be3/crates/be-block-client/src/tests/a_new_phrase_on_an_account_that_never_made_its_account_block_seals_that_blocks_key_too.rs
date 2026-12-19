use super::*;

/// An account with no contacts never made its account block: taking a new phrase keeps the old
/// secret in it, which makes the block, and it is made before the keys to seal again are read
/// (`contacts::set_recovery_key_in`), so the server takes the move and the new phrase is the
/// account's.
///
/// This guards the path rather than reproducing what went wrong on it: a harness owner already
/// holds a key sealed for itself when it connects, which the block's making seems to reuse, so
/// the move went through here even when the block was made after the read. be-host's device,
/// whose first move it was, had no such key, and its move was refused for leaving the block's
/// new key out: be-host-tests' a_new_recovery_phrase_unlocks_another_device_and_a_third_asks_to_pair
/// is the reproduction.
#[tokio::test]
async fn a_new_phrase_on_an_account_that_never_made_its_account_block_seals_that_blocks_key_too() {
    let harness = Harness::start().await;
    let rosa = harness.owner("rosa@example.com").await;
    let fresh = be_block_keys::RecoveryPhrase::generate().secret();
    crate::contacts::set_recovery_key(
        &rosa.connection(),
        rosa.account(),
        Some(rosa.keys().identity()),
        &fresh,
        &std::collections::HashMap::new(),
    )
    .await
    .expect("the server takes the new phrase")
    .expect("the old phrase opens everything it sealed");
    let after = crate::ask(
        be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
            &rosa.connection(),
            None,
            be_block_protocol::Query::RecoveryKey,
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        after.public,
        Some(fresh.public().0),
        "the new phrase is the account's"
    );

    harness.stop().await;
}
