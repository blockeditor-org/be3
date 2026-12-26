use super::*;

use be_block_protocol::{Op, Query, RecoveryKey, WrappedBy, WrappedKey};

/// A new phrase leaves a seal the old one does not open as it is, and never writes it: one that
/// took its place since the device read it stays. An editor's is no hindrance; the account's own,
/// from another of its devices, must be sealed again as any it made, so the move is refused.
#[tokio::test]
async fn a_seal_replaced_as_a_new_phrase_is_taken_is_never_put_back() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let editor = harness.member(&owner, "editor@example.com").await;
    let team = workspace(&owner, "Team").await;
    let key = owner.keys().scope_key(team).unwrap();
    let old = owner.keys().identity().public().0;
    let put = |sender: Uuid, sealed: &[u8]| {
        let wrap = WrappedKey {
            key,
            wrapped_by: WrappedBy::Account(owner.account()),
            sealed_by: Some(old),
            sealed_to: Some(old),
            sender,
            sealed: sealed.to_vec(),
        };
        plant_wrap(&harness, owner.organization(), &wrap);
    };
    put(owner.account(), b"made up");
    let read = crate::ask(be_block_protocol::read::<RecoveryKey, _>(
        &owner.connection(),
        None,
        Query::RecoveryKey,
    ))
    .await
    .unwrap();
    let not_administered = crate::contacts::not_administered(owner.account(), &read).unwrap();
    let fresh = be_block_keys::RecoveryPhrase::generate().secret();
    let moved = crate::contacts::new_identity(
        owner.account(),
        owner.keys().identity(),
        &[],
        &fresh,
        read.sealed,
        &std::collections::HashMap::new(),
        read.logs,
        &not_administered,
    )
    .unwrap();
    assert_eq!(moved.unopened.len(), 1);
    let connection = owner.connection();
    let take = async || {
        crate::ask(be_block_protocol::write::<(), _>(
            &connection,
            None,
            Op::SetRecoveryKey {
                public: fresh.public().0,
                signing: fresh.signing().0,
                sealed: moved.sealed.clone(),
                unopened: moved.unopened.clone(),
                changes: Vec::new(),
                retirements: moved.retirements.clone(),
            },
        ))
        .await
    };

    put(owner.account(), b"another device's");
    assert!(take().await.is_err());
    put(editor.account(), b"the editor's");
    take().await.unwrap();
    assert_eq!(
        wrap_to(&harness, key, owner.account()),
        (editor.account(), b"the editor's".to_vec())
    );

    harness.stop().await;
}
