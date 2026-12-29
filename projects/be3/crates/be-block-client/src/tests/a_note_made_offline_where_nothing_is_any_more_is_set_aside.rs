use super::*;

/// A note made offline in a workspace this account is taken out of whole, so the server says
/// nothing of the workspace to it: the note is set aside, not tried for ever, whether the server
/// refuses it or this device can not get it a key. Once it is discarded nothing is kept of the
/// workspace either.
#[tokio::test]
async fn a_note_made_offline_where_nothing_is_any_more_is_set_aside() {
    for outdated in [false, true] {
        let away = Away::start().await;
        let device = away.device();
        let note = note_offline(&device, "written while away", away.team).await;
        if outdated {
            away.outdate().await;
            away.back(&device).await;
            let key = device.known_summary(note).unwrap().key.unwrap();
            assert!(device.key_outdated(note, key).await.unwrap());
        }
        away.grant(Access::None).await;
        away.owner.tend().await.unwrap();
        away.back(&device).await;
        let drained = device.drain(|_| false).await.unwrap();
        assert_eq!(drained, [Drained::Unsent { block: note }], "{outdated}");
        let unsent = device.unsent();
        assert_eq!(unsent.len(), 1);
        assert_eq!(unsent[0].access, Some(Access::None));
        assert_eq!(device.expire_unsent(&unsent[0]).unwrap(), [(note, true)]);
        assert!(device.known_summary(away.team).is_none(), "nothing of it");

        away.harness.stop().await;
    }
}
