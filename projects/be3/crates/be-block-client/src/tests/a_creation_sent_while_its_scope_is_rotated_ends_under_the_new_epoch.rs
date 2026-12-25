use super::*;

/// Notes made offline are sent as an editor gives the workspace a new epoch, their requests
/// answered in turns: whichever the server takes first, each note ends under the new epoch once
/// both are through.
#[tokio::test]
async fn a_creation_sent_while_its_scope_is_rotated_ends_under_the_new_epoch() {
    let away = Away::start().await;
    let device = away.device();
    let mut notes = Vec::new();
    for number in 0..6 {
        notes.push(note_offline(&device, &format!("note {number}"), away.team).await);
    }
    away.outdate().await;
    away.back(&device).await;

    let (drained, tended) = tokio::join!(device.drain(|_| false), away.owner.tend());
    let _ = tended;
    let drained = drained.unwrap();
    away.owner.tend().await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.unsent(), [], "{drained:?}");
    for (number, note) in notes.into_iter().enumerate() {
        assert_eq!(text(&away.owner, note).await, format!("note {number}"));
        served_under_current_keys(&away, note).await;
    }

    away.harness.stop().await;
}
