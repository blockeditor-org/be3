use super::*;

use be_type_workspace::FolderContent;

/// A note made in a folder that can not be sent, and moved out of it: it is made where it is now,
/// whatever becomes of the folder.
#[tokio::test]
async fn a_note_moved_out_of_an_unsent_folder_is_made_where_it_is_now() {
    let away = Away::start().await;
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    let note = note_offline(&device, "first", folder).await;
    away.grant(Access::View).await;
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.unsent().len(), 2);

    let mine = workspace(&device, "Mine").await;
    device
        .set_parent(note, BlockParent::Block(mine))
        .await
        .expect("it moves on this device");
    assert_eq!(device.discard_unsent(folder).unwrap(), [folder]);
    assert_eq!(device.restore_unsent(note).unwrap(), [note]);
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    assert!(device.unsent().is_empty(), "{:?}", device.unsent());
    let reader = away.harness.second(&away.member).await;
    reader.refresh_keys(None).await.unwrap();
    assert_eq!(
        reader.summary(note).await.unwrap().parent,
        Some(BlockParent::Block(mine))
    );
    assert_eq!(text(&reader, note).await, "first");

    away.harness.stop().await;
}
