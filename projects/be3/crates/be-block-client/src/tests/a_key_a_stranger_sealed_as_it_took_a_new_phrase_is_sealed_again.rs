use super::*;

use be_block_graph::Access;
use be_block_protocol::{KeySet, Op, PutKeys, Unsealed};
use be_type_text::{TextBlock, TextContent};

/// A manager seals a workspace's key to a reader who is no contact of the manager's, and takes a
/// new phrase. The reader's devices open a stranger's seal by the key the logs name for it, which
/// is the new one, so whether the server stored the seal before the move or after it (from a
/// device still on the old phrase), key work lists the key until it is sealed with the new one.
#[tokio::test]
async fn a_key_a_stranger_sealed_as_it_took_a_new_phrase_is_sealed_again() {
    for stored_before in [true, false] {
        let harness = Harness::start().await;
        let owner = harness.owner("owner@example.com").await;
        let manager = harness.member(&owner, "manager@example.com").await;
        let reader = harness.member(&owner, "reader@example.com").await;
        assert!(manager.verified_identity(reader.account()).is_none());
        let team = workspace(&owner, "Team").await;
        let note = owner
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        owner
            .save(note, &TextBlock::of("for the team"), None)
            .await
            .unwrap();
        let identity = owner.verified_identity(manager.account()).unwrap();
        owner
            .share(team, manager.account(), Access::Manage, &identity)
            .await
            .unwrap();
        owner
            .grant(team, reader.account(), Access::View)
            .await
            .unwrap();
        manager.refresh_keys(None).await.unwrap();
        let scope = manager.keys().scope_key(team).unwrap();
        // A device on the old phrase seals as key work listed it.
        let public = reader.keys().identity().public();
        let seal = || async {
            let wrapped = vec![
                manager
                    .keys()
                    .seal_to(scope, reader.account(), &public)
                    .unwrap(),
            ];
            crate::ask(be_block_protocol::write::<(), _>(
                &manager.connection(),
                Some(manager.organization()),
                Op::PutKeys(PutKeys::Rows(KeySet {
                    keys: Vec::new(),
                    wrapped,
                })),
            ))
            .await
            .unwrap();
        };
        if stored_before {
            seal().await;
        }
        let fresh = new_phrase(
            &manager.connection(),
            manager.account(),
            manager.keys().identity(),
        )
        .await;
        if !stored_before {
            seal().await;
        }

        let moved = Peer::connect(
            PeerConfig::new(
                &harness.url,
                fresh,
                Credentials::Token(manager.token().to_owned()),
            )
            .organization(Some(manager.organization()))
            .chunker(ChunkerConfig::SMALL),
            MemoryStore::new(),
        )
        .await
        .unwrap();
        moved.refresh_keys(None).await.unwrap();
        let due = Unsealed {
            key: scope,
            account: reader.account(),
        };
        assert!(
            moved.key_work().await.unwrap().unsealed.contains(&due),
            "a seal of the replaced key's counts as the reader's (stored before: {stored_before})"
        );
        moved.tend().await.unwrap();
        assert!(!moved.key_work().await.unwrap().unsealed.contains(&due));
        assert_eq!(text(&reader, note).await, "for the team");

        harness.stop().await;
    }
}
