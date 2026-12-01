use super::*;

use be_block_protocol::OrganizationRole;

/// An administrator's device demotes another administrator, the server takes it, and the refs
/// refuse the row that keeps the demotion awaited. The organization's unsure row stays: a
/// restart then still reads its log first. Once the refs take rows again, the next read of the
/// organization's log writes the awaited row, even while the server withholds the demotion
/// (`Peer::keep_unkept` in `checked_organization`), and the unsure row goes: a device restarted
/// after that withholds the log served without it.
#[tokio::test]
async fn an_administrator_whose_refs_refused_a_demotion_s_awaited_row_keeps_the_organization_unsure_until_it_is_kept()
 {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let deputy = harness.member(&admin, "deputy@example.com").await;
    admin
        .set_role(deputy.account(), OrganizationRole::Administrator)
        .await
        .unwrap();
    let organization = admin.organization();

    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let device = harness.device(&admin, &refs, &store).await;
    device.checked_organization().await.unwrap();
    refs.refuse(refs::Table::Awaited, true);
    device
        .set_role(deputy.account(), OrganizationRole::Editor)
        .await
        .unwrap();
    let withheld = withhold_newest(&harness, organization, None);

    let restarted = harness.offline(&admin, &refs, &store);
    assert!(
        restarted.keys().is_unsure(organization).is_some(),
        "an organization whose awaited demotion the refs refused is unsure after a restart"
    );
    drop(restarted);

    refs.refuse(refs::Table::Awaited, false);
    assert!(
        matches!(device.checked_organization().await, Err(ClientError::Withheld(log)) if log == organization),
        "a log served without the awaited demotion is withheld"
    );
    drop(device);

    let restarted = harness.device(&admin, &refs, &store).await;
    assert!(
        restarted.keys().is_unsure(organization).is_none(),
        "the unsure row went once the awaited row was kept"
    );
    assert!(
        matches!(restarted.checked_organization().await, Err(ClientError::Withheld(log)) if log == organization),
        "a restart withholds the log served without the demotion"
    );
    withheld.serve(&harness);
    restarted.checked_organization().await.unwrap();
    harness.stop().await;
}
