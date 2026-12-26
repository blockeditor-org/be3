use super::*;

use be_block_protocol::{KeySet, Op, OrganizationRole, PutKeys};

/// An administrator seals the newest escrow key to another, its contact, as that one takes a
/// new phrase. The new phrase's device opens the seal to the replaced key, as its record
/// says the contact may not have followed, and seals it again to the new one, whether the server
/// stored it before the move or after it.
#[tokio::test]
async fn an_escrow_key_sealed_as_an_administrator_took_a_new_phrase_opens_with_the_new_one() {
    for stored_before in [true, false] {
        let harness = Harness::start().await;
        let owner = harness.owner("owner@example.com").await;
        let deputy = harness.member(&owner, "deputy@example.com").await;
        owner
            .set_role(deputy.account(), OrganizationRole::Administrator)
            .await
            .unwrap();
        owner.tend().await.unwrap();
        let old = deputy.keys().identity().public();
        let head = owner.checked_organization().await.unwrap().unwrap().head;
        let (escrow, keys) = owner.keys().mint_escrow(head).unwrap();
        let write = |put: PutKeys| async {
            crate::ask(be_block_protocol::write::<(), _>(
                &owner.connection(),
                Some(owner.organization()),
                Op::PutKeys(put),
            ))
            .await
            .unwrap();
        };
        write(PutKeys::Escrow {
            escrow: escrow.clone(),
            keys,
        })
        .await;
        let store = || {
            let wrapped = vec![
                owner
                    .keys()
                    .seal_to(escrow.id, deputy.account(), &old)
                    .unwrap(),
            ];
            write(PutKeys::Rows(KeySet {
                keys: Vec::new(),
                wrapped,
            }))
        };
        if stored_before {
            store().await;
        }
        let fresh = new_phrase(
            &deputy.connection(),
            deputy.account(),
            deputy.keys().identity(),
        )
        .await;
        if !stored_before {
            store().await;
        }

        let device = Peer::connect(
            PeerConfig::new(
                &harness.url,
                fresh,
                Credentials::Token(deputy.token().to_owned()),
            )
            .organization(Some(deputy.organization())),
            MemoryStore::new(),
        )
        .await
        .unwrap();
        device.refresh_keys(None).await.unwrap();
        assert!(
            device.keys().has(escrow.id),
            "the new phrase lacks the escrow key (stored before: {stored_before})"
        );
        assert!(
            device
                .key_work()
                .await
                .unwrap()
                .unsealed
                .iter()
                .all(|unsealed| unsealed.key != escrow.id),
            "the key was not sealed again to the new phrase"
        );

        harness.stop().await;
    }
}
