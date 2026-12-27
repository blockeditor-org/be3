use super::*;

use crate::contacts::KeptContact;

/// The account's block keeps a contact in a way only a later build knows; this build reads it
/// as unknown and, refreshing contacts, keeps it as it is rather than writing a record of its own
/// over it, which would lose the later build's entry and the rollback floor it holds.
#[tokio::test]
async fn a_kept_contact_a_later_build_wrote_is_kept_as_it_is() {
    let harness = Harness::start().await;
    let rosa = harness.owner("rosa@example.com").await;
    let guest = harness.member(&rosa, "guest@example.com").await;
    guest.refresh_contacts().await.unwrap();

    // Variant 9 of what the block keeps of a contact, which this build does not know.
    let mut w = be_wasm_schema::Writer::new();
    w.message(be_wasm_schema::Key::new(1), |w| {
        w.empty(be_wasm_schema::Key::new(9));
        Ok(())
    })
    .unwrap();
    let later = w.into_bytes();
    assert!(matches!(
        KeptContact::decode(&later, rosa.account()),
        Some(KeptContact::Later(_))
    ));
    let connection = guest.connection();
    let records =
        || crate::AccountRecords::open(&connection, guest.account(), guest.keys().identity());
    records()
        .await
        .unwrap()
        .expect("a person's account has its own block")
        .update(|_| {
            crate::peer::account_block::answered(vec![be_block::AccountBlock::set_contact(
                rosa.account(),
                Some(later.clone()),
            )])
        })
        .await
        .unwrap();

    guest.refresh_contacts().await.unwrap();
    let content = records().await.unwrap().unwrap().read().await.unwrap();
    assert_eq!(
        content
            .root()
            .contact(rosa.account())
            .map(|bytes| bytes.to_vec()),
        Some(later),
        "the later build's entry was replaced"
    );

    // A new link from Rosa, accepted on another device, leaves a letter with her card in
    // this account's mailbox; it is left unread rather than taken over the later entry.
    let code = crate::contacts::make_link(
        &rosa.connection(),
        rosa.keys().identity(),
        &crate::contacts::card(
            rosa.account(),
            rosa.keys().identity(),
            "Rosa",
            "rosa@example.com",
        ),
    )
    .await
    .unwrap();
    let second = harness.second(&guest).await;
    crate::contacts::accept_link(
        &second.connection(),
        second.keys().identity(),
        &crate::contacts::card(
            second.account(),
            second.keys().identity(),
            "guest@example.com",
            "guest@example.com",
        ),
        &code,
        crate::contacts::Expected::Contact,
        &Default::default(),
    )
    .await
    .unwrap();
    guest.refresh_contacts().await.unwrap();
    let content = records().await.unwrap().unwrap().read().await.unwrap();
    assert!(
        matches!(
            content
                .root()
                .contact(rosa.account())
                .and_then(|bytes| KeptContact::decode(bytes, rosa.account())),
            Some(KeptContact::Later(_))
        ),
        "a letter was taken over the later build's entry"
    );

    harness.stop().await;
}
