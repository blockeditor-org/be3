use be_block_protocol::OrganizationRole;

use super::*;

/// An administrator whom a block's log doesn't name makes its next key, after a change to the
/// organization another administrator's device has not read. That device reads the organization's
/// log again and writes under the key.
#[tokio::test]
async fn an_administrators_key_naming_a_newer_head_of_the_organizations_log_is_written_under() {
    let harness = Harness::start().await;
    let revoked = revoked_from(&harness, Access::Edit).await;
    let Revoked { admin, team, .. } = &revoked;
    let deputy = harness.member(admin, "deputy@example.com").await;
    let role = OrganizationRole::Administrator;
    admin.set_role(deputy.account(), role).await.unwrap();
    admin.tend().await.unwrap();
    deputy.refresh_keys(None).await.unwrap();
    deputy.learn_administrators().await;

    let carol = revoked.carol.account();
    admin.grant(*team, carol, Access::View).await.unwrap();
    harness.member(&deputy, "new@example.com").await;
    deputy.learn_administrators().await;
    deputy.access_log(*team).await.unwrap();
    relayed(&deputy, *team).await.unwrap();
    let made = deputy.keys().scope_key(*team).unwrap();
    assert_ne!(Some(made), admin.keys().scope_key(*team), "it made a key");

    admin.access_log(*team).await.unwrap();
    relayed(admin, *team).await.unwrap();
    assert!(admin.keys().trusted(made), "it is written under");
    assert_eq!(admin.keys().scope_key(*team), Some(made));

    harness.stop().await;
}
