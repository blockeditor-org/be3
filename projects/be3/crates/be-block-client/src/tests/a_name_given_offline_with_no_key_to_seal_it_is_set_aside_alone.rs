use super::*;

use be_type_workspace::FolderContent;

/// A folder named offline by someone who may only read it since, so no key comes to seal its
/// name with: the name is set aside, and what waits of other blocks goes.
#[tokio::test]
async fn a_name_given_offline_with_no_key_to_seal_it_is_set_aside_alone() {
    let away = Away::start().await;
    let folder = away
        .owner
        .create::<FolderContent>(BlockParent::Block(away.team))
        .await
        .unwrap();
    let laptop = away
        .harness
        .device(&away.member, &away.refs, &away.store)
        .await;
    laptop.summary(folder).await.unwrap();
    laptop.refresh_keys(None).await.unwrap();
    let mine = workspace(&laptop, "Mine").await;
    drop(laptop);
    let device = away.device();
    device
        .define(folder, |metadata| *metadata = BlockMetadata::named("Plans"))
        .await
        .unwrap();
    let note = note_offline(&device, "after it", mine).await;
    away.grant(Access::View).await;

    away.back(&device).await;
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Unsent { block: folder })
            && drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    assert_eq!(device.drain(|_| false).await.unwrap(), []);
    assert_eq!(device.unsent().len(), 1);

    away.harness.stop().await;
}
