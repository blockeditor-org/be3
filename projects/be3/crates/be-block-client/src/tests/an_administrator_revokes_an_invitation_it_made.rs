use super::*;

/// An administrator revokes an invitation it made: the link is the account's own, deleted with
/// no organization named, and the organization's invitations show it revoked.
#[tokio::test]
async fn an_administrator_revokes_an_invitation_it_made() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let organization = admin.organization();
    let card = crate::contacts::card(
        admin.account(),
        admin.keys().identity(),
        "Admin",
        "admin@example.com",
    );
    crate::contacts::invite(
        &admin.connection(),
        admin.keys().identity(),
        &card,
        organization,
        &crate::contacts::Pinned {
            root: admin.keys().organization_root(),
            escrow: admin.keys().escrow(),
            ..crate::contacts::Pinned::default()
        },
        &admin.checked_organization().await.unwrap().unwrap(),
    )
    .await
    .unwrap();
    let invitations = || async {
        be_block_protocol::read::<Vec<be_block_protocol::InvitationRow>, _>(
            &admin.connection(),
            Some(organization),
            be_block_protocol::Query::Invitations,
        )
        .await
        .unwrap()
        .unwrap()
    };
    let made = invitations().await;
    let [row] = made.as_slice() else {
        panic!("the invitation is listed once: {made:?}");
    };
    admin
        .revoke_invitation(row.id)
        .await
        .expect("the server takes the revocation");
    let after = invitations().await;
    assert!(
        after.iter().all(|row| !matches!(
            row.state,
            be_block_protocol::InvitationState::Waiting
                | be_block_protocol::InvitationState::Opened
        )),
        "the invitation is outstanding no more: {after:?}"
    );

    harness.stop().await;
}
