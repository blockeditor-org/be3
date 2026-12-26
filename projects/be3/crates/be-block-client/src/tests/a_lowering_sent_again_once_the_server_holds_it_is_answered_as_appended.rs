use super::*;

/// A device sends a revocation the server already took again, as it does when the first
/// write's answer was lost and its append landed after the read that found it missing: the
/// server answers it as appended (`access::holds_records`), and the log holds it once. Another
/// account sending it, a manager of the block too, is refused as before: the server tells no one else what its logs hold.
#[tokio::test]
async fn a_lowering_sent_again_once_the_server_holds_it_is_answered_as_appended() {
    let harness = Harness::start().await;
    let admin = harness.owner("admin@example.com").await;
    let bob = harness.member(&admin, "bob@example.com").await;
    let carol = harness.member(&admin, "carol@example.com").await;
    let team = workspace(&admin, "Team").await;
    admin
        .grant(team, carol.account(), Access::Manage)
        .await
        .unwrap();
    admin
        .grant(team, bob.account(), Access::View)
        .await
        .unwrap();
    let logged = admin.access_log(team).await.unwrap().len();
    let revocation = admin
        .grant_op(team, bob.account(), Access::None, None)
        .await
        .unwrap();
    admin
        .write_appending(vec![revocation.clone()])
        .await
        .unwrap();
    admin
        .write_appending(vec![revocation.clone()])
        .await
        .expect("a revocation the server holds is answered as appended");
    assert!(
        carol.write_appending(vec![revocation]).await.is_err(),
        "another account's record the server holds was answered as appended"
    );
    assert_eq!(admin.access_log(team).await.unwrap().len(), logged + 1);
    harness.stop().await;
}
