use super::*;

use be_type_workspace::FolderContent;

/// A note the server has is moved offline into a folder made offline: the server has it where it
/// was. A new epoch of the workspace, made before either is sent, gives the note its keys, and
/// both are then sent.
#[tokio::test]
async fn a_renewal_covers_a_block_moved_offline_into_an_unsent_folder() {
    let away = Away::start().await;
    let laptop = away
        .harness
        .device(&away.member, &away.refs, &away.store)
        .await;
    let note = laptop
        .create::<TextContent>(BlockParent::Block(away.team))
        .await
        .unwrap();
    laptop
        .save(note, &TextBlock::of("there already"), None)
        .await
        .unwrap();
    drop(laptop);
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    device.keep_move(note, BlockParent::Block(folder)).unwrap();
    away.outdate().await;

    away.back(&device).await;
    renew(&away, &device).await;
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Created { block: folder })
            && drained
                .iter()
                .any(|outcome| matches!(outcome, Drained::Moved { block, .. } if *block == note)),
        "{drained:?}"
    );
    let served = away.owner.summary(note).await.unwrap();
    assert_eq!(served.parent, Some(BlockParent::Block(folder)));
    assert_eq!(text(&away.owner, note).await, "there already");

    away.harness.stop().await;
}
