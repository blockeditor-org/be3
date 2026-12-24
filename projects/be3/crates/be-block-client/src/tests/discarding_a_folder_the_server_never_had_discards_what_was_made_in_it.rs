use super::*;

use be_type_workspace::FolderContent;

/// A folder with a note in it, made offline where access was lost since: the note can go nowhere
/// without the folder, so discarding the folder discards it. Discarding the note alone leaves the
/// folder to be restored, and the id of either may be used again.
#[tokio::test]
async fn discarding_a_folder_the_server_never_had_discards_what_was_made_in_it() {
    let away = Away::start().await;
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    let first = note_offline(&device, "first", folder).await;
    let second = note_offline(&device, "second", folder).await;
    away.grant(Access::View).await;
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.unsent().len(), 3);

    assert_eq!(device.discard_unsent(first).unwrap(), [first]);
    assert_eq!(device.unsent().len(), 2);
    assert_eq!(device.discard_unsent(folder).unwrap(), [folder, second]);
    assert!(device.unsent().is_empty());
    assert!(device.restore_unsent(second).unwrap().is_empty());

    away.grant(Access::Edit).await;
    device.summary(away.team).await.unwrap();
    device
        .create_with_id::<FolderContent>(folder, BlockParent::Block(away.team))
        .await
        .expect("nothing of the discarded folder is in the way");

    away.harness.stop().await;
}
