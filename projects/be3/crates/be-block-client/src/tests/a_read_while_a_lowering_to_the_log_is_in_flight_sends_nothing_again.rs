use super::*;

/// An owner's revocation is lost before the server takes it, and another lowering to the team's
/// log is in flight when the device reads the log: the read may have been answered before that
/// lowering landed, so it sends nothing again, keeps every unsent lowering, and tells nothing.
/// Once nothing is in flight, the next read sends the revocation again.
#[tokio::test]
async fn a_read_while_a_lowering_to_the_log_is_in_flight_sends_nothing_again() {
    let lost = LostRevocation::losing(Lose::RequestCut).await;
    lost.reconnect_through_relay().await;
    let unsent = lost.tablet.kept_refs().unsent_lowerings(lost.team);
    assert_eq!(unsent.len(), 1, "the lost revocation is kept");
    let record = unsent[0].log_records()[0].clone();
    let writes = lost
        .relay
        .count(|method, _| method == be_block_protocol::server::__args::SERVER_WRITE);

    let in_flight = lost
        .tablet
        .keys()
        .sending(&record)
        .expect("the revocation lowers");
    lost.tablet.checked_access(lost.team).await.unwrap();
    assert_eq!(
        *writes.borrow(),
        0,
        "a read while a lowering was in flight sent one again"
    );
    assert_eq!(
        lost.tablet.kept_refs().unsent_lowerings(lost.team),
        unsent,
        "a read while a lowering was in flight changed what is kept to send again"
    );
    assert!(lost.tablet.take_lowerings().is_empty());
    assert!(lost.tablet.keys().is_unsure(lost.team).is_some());

    lost.tablet.keys().sent(in_flight, false);
    lost.tablet.checked_access(lost.team).await.unwrap();
    assert_eq!(*writes.borrow(), 1, "the revocation was not sent again");
    assert_eq!(lost.logged_now().await, lost.logged + 1);
    lost.stop().await;
}
