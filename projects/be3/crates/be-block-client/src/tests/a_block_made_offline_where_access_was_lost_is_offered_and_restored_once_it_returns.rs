use super::*;

use be_type_workspace::FolderContent;

/// A folder with a note in it, made offline in a workspace this account may only view since, is
/// set aside, and offered again once the workspace may be edited, though the server never had
/// either to say so: also after the device starts again, and after access is lost and returns
/// once more. Restoring either restores both, and what this device then reads of them before the
/// outbox drains does not set them aside again.
#[tokio::test]
async fn a_block_made_offline_where_access_was_lost_is_offered_and_restored_once_it_returns() {
    let away = Away::start().await;
    let mut device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    let note = note_offline(&device, "written while away", folder).await;

    away.grant(Access::View).await;
    away.back(&device).await;
    assert_eq!(
        device.drain(|_| false).await.unwrap(),
        [
            Drained::Unsent { block: folder },
            Drained::Unsent { block: note }
        ]
    );
    let offered = |device: &Peer<MemoryStore>| {
        let unsent = device.unsent();
        let of = |block: Uuid| unsent.iter().find(|unsent| unsent.block == block).unwrap();
        assert_eq!((of(folder).made_in, of(note).made_in), (None, Some(folder)));
        assert_eq!(of(folder).access.can_edit(), of(note).access.can_edit());
        of(folder).access.can_edit()
    };
    for restored in [note, folder] {
        device.summary(away.team).await.unwrap();
        assert!(!offered(&device), "offered where it may not be made");
        drop(device);
        away.grant(Access::Edit).await;
        device = away.device();
        away.back(&device).await;
        assert!(!offered(&device), "offered before it heard");
        let listed = device.pending().unsent_revision;
        device.summary(away.team).await.unwrap();
        assert!(offered(&device), "not offered though it may be made again");
        assert_ne!(
            device.pending().unsent_revision,
            listed,
            "the list is not read again"
        );

        assert_eq!(device.restore_unsent(restored).unwrap(), [folder, note]);
        for block in [folder, note] {
            let read = device.summary(block).await.unwrap();
            device.learn(&[read]).await.unwrap();
        }
        assert!(device.unsent().is_empty(), "set aside again as it is read");
        if restored == note {
            away.grant(Access::View).await;
            device.drain(|_| false).await.unwrap();
        }
    }
    let drained = device.drain(|_| false).await.unwrap();
    for block in [folder, note] {
        assert!(drained.contains(&Drained::Created { block }), "{drained:?}");
    }
    assert_eq!(text(&away.owner, note).await, "written while away");

    away.harness.stop().await;
}
