use super::*;

/// The server takes a note's creation, and its answer is lost: the note waits in the outbox as if
/// it were not there. A new epoch of its workspace gives it its keys as any block there, and the
/// note is then sent and read.
#[tokio::test]
async fn a_renewal_covers_a_block_whose_creation_the_server_took_unheard() {
    let away = Away::start().await;
    let device = away.device();
    let note = note_offline(&device, "written while away", away.team).await;
    let relay = Arc::new(be_block_fault_relay::Relay::start(
        away.harness
            .url
            .trim_start_matches("ws://")
            .parse()
            .unwrap(),
    ));
    reconnect_through(&relay, &device, &away.member).await;
    let _ = lose_answer(&relay, device.drain(|_| false)).await;
    away.owner
        .summary(note)
        .await
        .expect("the server took the note");
    assert!(device.creating(note), "its answer was heard");
    away.outdate().await;

    away.back(&device).await;
    renew(&away, &device).await;
    device.drain(|_| false).await.unwrap();
    assert!(!device.creating(note) && device.unsent().is_empty());
    assert_eq!(text(&away.owner, note).await, "written while away");
    served_under_current_keys(&away, note).await;

    away.harness.stop().await;
}
