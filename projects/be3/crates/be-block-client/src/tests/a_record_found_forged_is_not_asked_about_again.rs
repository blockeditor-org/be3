use super::*;

#[tokio::test]
async fn a_record_found_forged_is_not_asked_about_again() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let guest = harness.member(&owner, "guest@example.com").await;
    let other = harness.member(&owner, "other@example.com").await;
    let block = Uuid::new_v4();
    // `other` is no contact of the guest's, so it takes the guest's key from the server.
    let liar = be_block_keys::RecoveryPhrase::generate().secret();
    let hello = wrote(owner.organization(), block, b"hello");
    let forged = liar.sign(&hello);
    let verify = async |said: &be_block_keys::Statement, signature: &[u8]| {
        other
            .verify_authored(guest.account(), said, signature, None)
            .await
            .unwrap()
    };
    assert_eq!(verify(&hello, &forged).await, Signer::Bad);

    // The server now names the forger's key as the guest's. Asked again, the record found
    // forged is answered from what this device learned, without the server; a record it never
    // asked about is checked against the key the server names now.
    harness
        .database()
        .execute(
            "UPDATE recovery_keys SET signing = ?1 WHERE account_id = ?2",
            rusqlite::params![liar.signing().0.to_vec(), guest.account().to_string()],
        )
        .unwrap();
    assert_eq!(
        verify(&hello, &forged).await,
        Signer::Bad,
        "a forged row shown again costs no round trip"
    );
    let hullo = wrote(owner.organization(), block, b"hullo");
    let new = liar.sign(&hullo);
    assert_eq!(
        verify(&hullo, &new).await,
        Signer::Changed,
        "a record not asked about before is asked about"
    );
    harness.stop().await;
}
