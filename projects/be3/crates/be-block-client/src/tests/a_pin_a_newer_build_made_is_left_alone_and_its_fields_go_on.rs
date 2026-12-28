use super::*;
use crate::{
    AccountRecords,
    contacts::{Pinned, keep_pin, pinned, seal_pin},
    peer::account_block::answered,
};

/// A pin the account's block holds in a way only a newer build reads is not replaced, by a letter's
/// or by this device's own. One it reads all but a field of is, and the field goes on.
#[tokio::test]
async fn a_pin_a_newer_build_made_is_left_alone_and_its_fields_go_on() {
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen)]
    struct NewerPin {
        root: Option<be_block_keys::EntryHash>,
        escrow: Option<be_block_protocol::EscrowKey>,
        made: u64,
        note: String,
    }

    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let member = harness.member(&admin, "member@example.com").await;
    member.refresh_contacts().await.unwrap();
    let (account, organization) = (member.account(), admin.organization());
    let (connection, keys) = (member.connection(), member.keys());
    let block = AccountRecords::open(&connection, account, keys.identity())
        .await
        .unwrap()
        .expect("the member has a block");
    let newer = be_wasm_schema::encode(&NewerPin {
        root: None,
        escrow: None,
        made: 1,
        note: "why".to_owned(),
    })
    .unwrap();
    let pin = pinned(&connection, account, keys.identity(), organization)
        .await
        .unwrap()
        .expect("the member pins the organization");

    for kept in [vec![0xff], newer] {
        let read = Pinned::decode(&kept);
        block
            .update(move |_| {
                answered(vec![be_block::AccountBlock::set_pin(
                    organization,
                    Some(kept.clone()),
                )])
            })
            .await
            .unwrap();
        let held = async || {
            let content = block.read().await.unwrap();
            content.root().pin(organization).unwrap().to_vec()
        };
        let before = held().await;
        let check = |now: Vec<u8>| match &read {
            None => assert_eq!(now, before),
            Some(read) => {
                let now = Pinned::decode(&now).unwrap();
                assert_eq!(now.root, pin.root);
                assert!(!now.rest.is_empty());
                assert_eq!(now.rest, read.rest);
            }
        };
        harness
            .database()
            .execute(
                "INSERT INTO mailbox (account_id, sender_id, kind, letter, created)
                 VALUES (?1, ?2, 'pinned', ?3, unixepoch())",
                rusqlite::params![
                    account.to_string(),
                    admin.account().to_string(),
                    be_wasm_schema::encode(&be_block_protocol::Letter::Pinned {
                        organization,
                        sealed: seal_pin(keys.identity(), organization, &pin),
                    })
                    .unwrap()
                ],
            )
            .unwrap();
        member.refresh_contacts().await.unwrap();
        check(held().await);
        keep_pin(&connection, account, keys.identity(), organization, &pin)
            .await
            .unwrap();
        check(held().await);
    }

    harness.stop().await;
}
