use super::*;

use be_block_graph::Access;
use be_block_protocol::{KeySet, Op, PutKeys, Unsealed};
use be_type_text::{TextBlock, TextContent};

/// A manager's device seals a workspace's key to a reader who is no contact of the manager's,
/// with the key the workspace's log named as it looked, while the reader takes a new phrase. No
/// device of the reader opens a stranger's seal with the phrase it replaced, so whether the
/// server stored the seal before the move or after it, key work lists the key until it is
/// sealed to the new one, and the manager's next `tend` reads that one in the log.
#[tokio::test]
async fn a_key_a_stranger_sealed_as_its_reader_took_a_new_phrase_reaches_the_new_one() {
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
        // Key work of the manager's, sealed to the key the log names before the move.
        let old = reader.keys().identity().public();
        let seal = || async {
            let wrapped = vec![
                manager
                    .keys()
                    .seal_to(scope, reader.account(), &old)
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
            &reader.connection(),
            reader.account(),
            reader.keys().identity(),
        )
        .await;
        if !stored_before {
            seal().await;
        }

        let due = Unsealed {
            key: scope,
            account: reader.account(),
        };
        assert!(
            manager.key_work().await.unwrap().unsealed.contains(&due),
            "a seal to the replaced key counts as the reader's (stored before: {stored_before})"
        );
        // A device whose log still names the replaced key seals to it again to no effect.
        let stale = wrap_to(&harness, scope, reader.account());
        seal().await;
        assert_eq!(wrap_to(&harness, scope, reader.account()), stale);

        manager.tend().await.unwrap();
        assert!(!manager.key_work().await.unwrap().unsealed.contains(&due));
        let device = Peer::connect(
            PeerConfig::new(
                &harness.url,
                fresh,
                Credentials::Token(reader.token().to_owned()),
            )
            .organization(Some(reader.organization()))
            .chunker(ChunkerConfig::SMALL),
            MemoryStore::new(),
        )
        .await
        .unwrap();
        assert_eq!(text(&device, note).await, "for the team");

        harness.stop().await;
    }
}
