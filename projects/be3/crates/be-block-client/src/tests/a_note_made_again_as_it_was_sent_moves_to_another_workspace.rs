use super::*;

use be_type_workspace::FolderContent;

/// The note was made again as it was sent, its folder having moved, so this device holds a key of
/// it that the server never took: the move takes the others along and leaves that one.
#[tokio::test]
async fn a_note_made_again_as_it_was_sent_moves_to_another_workspace() {
    let away = Away::start().await;
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    let note = note_offline(&device, "in it", folder).await;
    for parent in [BlockParent::Detached, BlockParent::Root] {
        device.set_parent(folder, parent).await.unwrap();
    }
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    let keys = device.keys().keys_of(note, KeyKind::Data);
    assert!(keys.iter().any(|row| device.keys().unmade(row.id)));

    let mine = workspace(&device, "Mine").await;
    device
        .set_parent(note, BlockParent::Block(mine))
        .await
        .expect("it moves");
    let reader = away.harness.second(&away.member).await;
    reader.refresh_keys(None).await.unwrap();
    assert_eq!(text(&reader, note).await, "in it");

    away.harness.stop().await;
}
