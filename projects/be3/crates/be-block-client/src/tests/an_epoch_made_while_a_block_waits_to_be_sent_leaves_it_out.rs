use super::*;

/// A note made offline waits in the outbox when its workspace needs a new epoch, a viewer having
/// been one of those who held the last: the epoch gives the note no keys, which the server would
/// refuse for a block it does not have, and the whole epoch with them. What is made next in the
/// workspace is made, and the note is sent and read, its name and what it says sealed under the
/// new epoch alone.
#[tokio::test]
async fn an_epoch_made_while_a_block_waits_to_be_sent_leaves_it_out() {
    let away = Away::start().await;
    let device = away.device();
    let note = note_offline(&device, "written while away", away.team).await;
    away.outdate().await;

    away.back(&device).await;
    assert!(device.creating(note));
    renew(&away, &device).await;

    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    assert_eq!(text(&away.owner, note).await, "written while away");
    served_under_current_keys(&away, note).await;

    away.harness.stop().await;
}
