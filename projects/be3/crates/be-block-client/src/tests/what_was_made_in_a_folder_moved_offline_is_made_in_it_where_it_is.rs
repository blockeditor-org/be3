use super::*;

use be_type_workspace::FolderContent;

/// A folder made offline at the top, with keys of its own, and moved into a workspace before it
/// is sent: it is made again for there, and so is the note made in it, whose key was locked with
/// the folder's first one.
#[tokio::test]
async fn what_was_made_in_a_folder_moved_offline_is_made_in_it_where_it_is() {
    let away = Away::start().await;
    let device = away.device();
    let folder = device
        .keep_creation(
            Uuid::now_v7(),
            FolderContent::CONTENT_TYPE,
            BlockParent::Root,
            &BlockMetadata::named("Plans"),
            false,
        )
        .await
        .unwrap()
        .id;
    let note = note_offline(&device, "in it", folder).await;
    for parent in [BlockParent::Detached, BlockParent::Block(away.team)] {
        device.set_parent(folder, parent).await.unwrap();
    }
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    assert!(device.unsent().is_empty(), "{:?}", device.unsent());
    assert_eq!(device.drain(|_| false).await.unwrap(), []);
    served_under_current_keys(&away, note).await;
    away.owner.refresh_keys(None).await.unwrap();
    assert_eq!(
        away.owner.summary(folder).await.unwrap().parent,
        Some(BlockParent::Block(away.team))
    );
    assert_eq!(text(&away.owner, note).await, "in it");

    away.harness.stop().await;
}
