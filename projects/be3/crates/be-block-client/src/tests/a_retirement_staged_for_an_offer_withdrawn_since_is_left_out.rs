use super::*;

use be_block_graph::Access;

/// A device can't take back what it staged for a new phrase, so one entry that no longer goes in its
/// log would keep the account from ever taking that phrase.
#[tokio::test]
async fn a_retirement_staged_for_an_offer_withdrawn_since_is_left_out() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let alice = harness.member(&admin, "alice@example.com").await;
    let bob = harness.member(&admin, "bob@example.com").await;
    befriend(&alice, &bob).await;
    let plans = workspace(&alice, "Plans").await;
    let bobs = alice.verified_identity(bob.account()).unwrap();
    alice
        .share(plans, bob.account(), Access::Edit, &bobs)
        .await
        .unwrap();
    let note = alice
        .create::<TextContent>(BlockParent::Block(plans))
        .await
        .unwrap();
    alice.transfer(note, bob.account()).await.unwrap();

    let before = crate::ask(
        be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
            &bob.connection(),
            None,
            be_block_protocol::Query::RecoveryKey,
        ),
    )
    .await
    .unwrap();
    assert!(before.logs.iter().any(|log| log.log == note));
    let fresh = be_block_keys::RecoveryPhrase::generate().secret();
    let resealed = crate::contacts::new_identity(
        bob.account(),
        bob.keys().identity(),
        &[],
        &fresh,
        before.sealed.clone(),
        &std::collections::HashMap::new(),
        before.logs.clone(),
        &crate::contacts::not_administered(bob.account(), &before).unwrap(),
    )
    .expect("the old phrase opens everything it sealed");
    let (public, signing) = (fresh.public().0, fresh.signing().0);
    crate::ask(be_block_protocol::write::<(), _>(
        &bob.connection(),
        None,
        be_block_protocol::Op::StageRecoveryKey(be_block_protocol::RecoveryKeyPart {
            public,
            signing,
            sealed: resealed.sealed,
            unopened: Vec::new(),
            retirements: resealed.retirements,
        }),
    ))
    .await
    .unwrap();

    alice.transfer(note, alice.account()).await.unwrap();
    crate::ask(be_block_protocol::write::<(), _>(
        &bob.connection(),
        None,
        be_block_protocol::Op::SetRecoveryKey {
            public,
            signing,
            sealed: Vec::new(),
            unopened: Vec::new(),
            changes: Vec::new(),
            retirements: Vec::new(),
        },
    ))
    .await
    .unwrap();

    harness.stop().await;
}
