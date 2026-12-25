use super::*;

use be_block_protocol::OrganizationRole;

/// A grantee who reaches a block only from inside a workspace holds its key, which a demotion
/// outdates, and cannot make a new one, which is wrapped under the workspace's. What they say in
/// its log offline waits for the workspace's manager to make it, as for any key on its way, and
/// is not given back (`WITHHELD_DRAINS`).
#[tokio::test]
async fn a_log_entry_waits_for_who_may_make_its_new_key_however_many_drains_it_takes() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let deputy = harness.member(&admin, "deputy@example.com").await;
    let manager = harness.member(&admin, "manager@example.com").await;
    let grantee = harness.member(&admin, "grantee@example.com").await;
    befriend(&manager, &grantee).await;
    let team = workspace(&manager, "Team").await;
    let inner = manager
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let public = manager.verified_identity(grantee.account()).unwrap();
    manager
        .share(inner, grantee.account(), Access::Edit, &public)
        .await
        .unwrap();
    assert!(grantee.holds_key(inner).await.unwrap());
    grantee.detach();
    let along = be_block_content::Along::default();
    let kept = grantee.append(inner, "test.app", b"said", along).await;
    let Ok(Appended::Kept { id }) = kept else {
        panic!("an entry said offline is kept: {kept:?}");
    };

    for role in [OrganizationRole::Administrator, OrganizationRole::Editor] {
        admin.set_role(deputy.account(), role).await.unwrap();
        admin.tend().await.unwrap();
    }
    let token = grantee.token();
    let (connection, signed_in) =
        Connection::connect(&harness.url, &Clock::real(), &Credentials::Token(token))
            .await
            .expect("the server signs the device in");
    grantee.attach(connection, signed_in.token.0).await.unwrap();
    grantee.tend().await.unwrap();
    assert!(grantee.holds_key(inner).await.unwrap());
    for _ in 0..=crate::peer::WITHHELD_DRAINS {
        assert_eq!(grantee.drain(|_| false).await.unwrap(), []);
        assert_eq!(grantee.unsealed_entries(inner), [id]);
    }

    manager.tend().await.unwrap();
    grantee.keys_changed();
    grantee.refresh_keys(None).await.unwrap();
    let drained = grantee.drain(|_| false).await.unwrap();
    assert!(
        matches!(drained[..], [Drained::Appended { id: sent, .. }] if sent == id),
        "sealed and sent once its new key came: {drained:?}"
    );
    harness.stop().await;
}
