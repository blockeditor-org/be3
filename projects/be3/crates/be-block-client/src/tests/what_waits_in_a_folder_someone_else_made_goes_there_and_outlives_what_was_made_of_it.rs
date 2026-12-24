use super::*;

use be_block_protocol::ErrorCode;
use be_type_workspace::FolderContent;

/// A folder made offline under the id of one someone else made meanwhile: the server has theirs,
/// so a note made in it goes there, signed and locked for theirs. Only what was made of the
/// folder itself waits to be discarded, and a note of it that waits for another reason stays.
#[tokio::test]
async fn what_waits_in_a_folder_someone_else_made_goes_there_and_outlives_what_was_made_of_it() {
    let away = Away::start().await;
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Ours", away.team).await;
    device
        .define(folder, |metadata| *metadata = BlockMetadata::named("Named"))
        .await
        .unwrap();
    let note = note_offline(&device, "in it", folder).await;
    away.owner
        .create_with_id::<FolderContent>(folder, BlockParent::Block(away.team))
        .await
        .unwrap();
    away.back(&device).await;
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::SetAside {
            block: folder,
            why: crate::Aside::Refused(ErrorCode::BlockAlreadyExists)
        }) && drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    served_under_current_keys(&away, note).await;
    let listed = away
        .owner
        .list(Listing::Children(BlockParent::Block(folder)))
        .await
        .unwrap();
    assert_eq!(
        listed.iter().map(|note| note.id).collect::<Vec<_>>(),
        [note]
    );
    device
        .create::<TextContent>(BlockParent::Block(folder))
        .await
        .expect("a note is made in it online");

    device.detach();
    let waiting = note_offline(&device, "refused", folder).await;
    device
        .move_to_unsent(waiting, Some(crate::Aside::KeyOutdated))
        .unwrap();
    assert_eq!(device.discard_unsent(folder).unwrap(), [folder]);
    assert_eq!(
        device
            .unsent()
            .iter()
            .map(|unsent| (unsent.block, unsent.made_in))
            .collect::<Vec<_>>(),
        [(waiting, None)]
    );
    away.harness.stop().await;
}
