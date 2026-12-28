use super::*;

/// A lowering whose answer was lost, and whose operation this build cannot send as the one that
/// kept it did, is told as one that did not go through once the log shows that it did not land.
#[tokio::test]
async fn a_lowering_another_build_sent_that_did_not_land_is_told_not_sent_again() {
    let lost = LostRevocation::losing(Lose::RequestCut).await;
    lost.reconnect_through_relay().await;
    let refs = lost.tablet.kept_refs();
    let mut unsent = refs.unsent_lowerings(lost.team);
    for sent in &mut unsent {
        sent.op = None;
    }
    refs.set_unsure(lost.team, Some(unsent)).unwrap();
    let writes = lost
        .relay
        .count(|method, _| method == be_block_protocol::server::__args::SERVER_WRITE);

    lost.tablet.checked_access(lost.team).await.unwrap();
    assert_eq!(*writes.borrow(), 0, "nothing is sent again");
    assert_eq!(
        lost.tablet.take_lowerings(),
        [Lowering::DidNotGoThrough(lost.team)]
    );
    assert!(refs.unsure().is_empty());
    assert_eq!(lost.logged_now().await, lost.logged);
    lost.stop().await;
}
