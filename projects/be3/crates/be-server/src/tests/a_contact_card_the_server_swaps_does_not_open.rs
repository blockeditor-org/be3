use super::*;
use be_block_keys::{CardRole, ContactCard, InviteCode, RecoveryPhrase};

#[tokio::test]
async fn a_contact_card_the_server_swaps_does_not_open() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let owner_id = owner.id();
    let mut other = harness.member("other@example.com").await;

    let honest = ContactCard {
        account: owner_id.into_bytes(),
        public: RecoveryPhrase::generate().secret().public(),
        signing: RecoveryPhrase::generate().secret().signing(),
        display_name: "Owner".into(),
        email: "owner@example.com".into(),
        rest: Default::default(),
    };
    let code = InviteCode::generate();
    let link = Uuid::from_bytes(code.lookup());
    let response = owner
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::CreateLink {
                link,
                card: honest.seal(&code, CardRole::Owner),
                kind: be_block_protocol::LinkKind::Contact,
                signed: None,
            })
        })
        .await;
    assert!(matches!(response, Ok(())), "{response:?}");

    let forged = ContactCard {
        public: RecoveryPhrase::generate().secret().public(),
        ..honest.clone()
    };
    let database = metadata_database(&harness.directory);
    database
        .execute(
            "UPDATE links SET card = ?1 WHERE id = ?2",
            rusqlite::params![
                forged.seal(&InviteCode::generate(), CardRole::Owner),
                link.to_string()
            ],
        )
        .unwrap();

    let Ok(found) = other
        .call(|peer| peer.read::<be_block_protocol::Link>(be_block_protocol::Query::Link(link)))
        .await
    else {
        panic!("the link could not be read");
    };
    assert!(
        ContactCard::open(&code, CardRole::Owner, &found.card).is_err(),
        "a card the server put in place opened with the code"
    );

    harness.stop().await;
}
