use super::*;

use be_block_graph::Access;
use be_block_keys::{Authority, Grant, Level, Member, Record};

/// A new phrase retires the account's old keys in every log that holds one of them, so a record
/// someone else signs about the account, in a log of their own, gives it a key there only where it
/// carries the one the account holds: a ban, a revocation, whatever keys it names, and an agent's
/// sign-out ask nothing of whom they name.
#[tokio::test]
async fn a_record_about_an_account_never_keeps_it_from_a_new_phrase() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let organization = owner.organization("team").await;
    let owner_id = owner.id();
    let block = owner.scope_root(owner_id, BlockParent::Root).await.block;
    let mut stranger = harness.member("stranger@example.com").await;
    let mut friend = harness.member("friend@example.com").await;
    let joined = owner.invite(organization).await.unwrap();
    assert!(matches!(friend.accept(joined, &[]).await, Ok(())));
    friend.open(organization).await;
    let (stranger_id, friend_id) = (stranger.id(), friend.id());
    owner.grant(block, friend_id, Access::View).await.unwrap();

    owner.ban(block, stranger_id).await.unwrap();
    let made_up = be_block_keys::RecoveryPhrase::generate().secret();
    for (account, lowers) in [(stranger_id, false), (friend_id, true)] {
        let log = decode_steps(owner.access_log(Some(block)).await.unwrap());
        let signed = be_block_keys::Entry::sign(
            &test_secret(owner_id),
            owner_id.into_bytes(),
            owner.block_log(block),
            log.last().map(be_block_keys::Step::hash),
            lowers,
            Record::Grant(Grant {
                grantee: account.into_bytes(),
                identity: made_up.identity(),
                level: Level::None,
                authority: Authority::Log,
            }),
        );
        owner
            .send_grant(block, account, Access::None, Some(signed.encode()))
            .await
            .unwrap();
    }
    let (log, checked) = owner.organization_log().await.unwrap();
    let signed = be_block_keys::Entry::sign(
        &test_secret(owner_id),
        owner_id.into_bytes(),
        log,
        Some(checked.head),
        false,
        Record::Member(Member {
            account: stranger_id.into_bytes(),
            identity: None,
            member: false,
            agent: true,
            invitation: None,
        }),
    )
    .encode();
    owner
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::AppendLog(
                be_block_protocol::LogRecord::Member {
                    signed: signed.clone(),
                    revocations: Vec::new(),
                },
            ))
        })
        .await
        .unwrap();

    stranger.new_phrase(stranger_id).await;
    friend.new_phrase(friend_id).await;
}
