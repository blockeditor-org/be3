use be_block::{OrganizationPolicies, OrganizationPoliciesContent};
use be_block_protocol::ErrorCode;

use super::an_organizations_policies_are_read_by_its_members_and_enforced_by_the_server::set_policies;
use super::*;

#[tokio::test]
async fn a_full_organization_still_takes_its_policies_and_lets_go_of_blocks() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let file = admin
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    // Past the quota it is lowered to, which is less than the organization holds already.
    let quota = |bytes| [OrganizationPolicies::set_storage_quota(Some(bytes))];
    let policies = set_policies(&admin, &quota(1024 * 1024)).await;
    let settings = BlockParent::Block(admin.organization_settings());
    let unused = admin
        .create::<OrganizationPoliciesContent>(settings)
        .await
        .unwrap();
    let mut lowered = OrganizationPoliciesContent::default();
    lowered.apply(&quota(1)[0]);
    let head = admin.summary(policies).await.unwrap().head;
    admin.save(policies, &lowered, head).await.unwrap();
    let full = async |peer: &Peer<MemoryStore>, seed| match super::upload(
        peer,
        vec![pseudorandom(64, seed)],
    )
    .await
    {
        Ok(_) => false,
        Err(ClientError::Refused(ErrorCode::OverQuota, _)) => true,
        Err(error) => panic!("expected a refusal past the quota, not {error}"),
    };
    assert!(full(&admin, 1).await);

    admin
        .set_parent(file, BlockParent::Detached)
        .await
        .expect("a full organization would not let go of a block");
    assert!(full(&admin, 2).await, "it stays charged until collected");

    let into_unused = admin.save(unused, &lowered, None).await;
    assert!(
        matches!(
            into_unused,
            Err(ClientError::Refused(ErrorCode::OverQuota, _))
        ),
        "only the policies in force pass the quota: {into_unused:?}"
    );

    let mut raised = OrganizationPoliciesContent::default();
    raised.apply(&quota(1024 * 1024 * 1024)[0]);
    let head = admin.summary(policies).await.unwrap().head;
    admin
        .save(policies, &raised, head)
        .await
        .expect("a full organization would not take its raised quota");
    assert!(!full(&admin, 3).await, "the raised quota did not apply");

    harness.stop().await;
}
