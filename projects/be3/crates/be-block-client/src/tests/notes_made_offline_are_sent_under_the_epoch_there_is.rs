use super::*;

/// Notes made and written offline cost their workspace no new epoch when they are sent: with no
/// one's access lowered meanwhile, the one they were sealed under holds, for each and for all.
#[tokio::test]
async fn notes_made_offline_are_sent_under_the_epoch_there_is() {
    let away = Away::start().await;
    let device = away.device();
    let before = epochs(&device, away.team);
    let mut notes = Vec::new();
    for number in 0..3 {
        notes.push(note_offline(&device, &format!("note {number}"), away.team).await);
    }
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    assert!(device.unsent().is_empty() && device.pending().operations == 0);
    device.refresh_keys(None).await.unwrap();
    assert_eq!(epochs(&device, away.team), before);
    for note in notes {
        assert_eq!(device.keys().keys_of(note, KeyKind::Data).len(), 1);
        served_under_current_keys(&away, note).await;
    }

    away.harness.stop().await;
}
