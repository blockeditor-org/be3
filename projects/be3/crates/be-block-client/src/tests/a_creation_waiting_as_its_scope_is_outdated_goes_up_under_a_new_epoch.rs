use super::*;

use be_type_workspace::FolderContent;

/// A folder made offline and a note in it, sent once someone who held the workspace's epoch lost
/// access: the device makes a new one, and neither one's name nor what the note says goes up under
/// a key of the old. A device that then reads them holds no other key of theirs.
#[tokio::test]
async fn a_creation_waiting_as_its_scope_is_outdated_goes_up_under_a_new_epoch() {
    let away = Away::start().await;
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    let note = note_offline(&device, "written while away", folder).await;
    away.outdate().await;
    let before = epochs(&device, away.team);

    away.back(&device).await;
    let drained = device.drain(|_| false).await.unwrap();
    for block in [folder, note] {
        assert!(drained.contains(&Drained::Created { block }), "{drained:?}");
        served_under_current_keys(&away, block).await;
    }
    assert_eq!(
        epochs(&device, away.team),
        before + 1,
        "one epoch covers all that waited"
    );
    assert_eq!(text(&away.owner, note).await, "written while away");

    // Read again by the device that made them, and after it starts again.
    assert_eq!(text(&device, note).await, "written while away");
    drop(device);
    let device = away.device();
    away.back(&device).await;
    assert_eq!(text(&device, note).await, "written while away");
    device
        .save(note, &TextBlock::of("and more"), None)
        .await
        .unwrap();

    away.harness.stop().await;
}
