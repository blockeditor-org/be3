use super::*;

use be_type_workspace::FolderContent;

/// A folder with no content named offline, its name sent once someone who held the workspace's
/// epoch lost access: it goes up under a key of the new one.
#[tokio::test]
async fn a_name_given_offline_is_sealed_again_once_its_scope_is_outdated() {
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
    drop(laptop);
    let device = away.device();
    device
        .define(folder, |metadata| *metadata = BlockMetadata::named("Plans"))
        .await
        .unwrap();
    away.outdate().await;

    away.back(&device).await;
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Defined { block: folder }),
        "{drained:?}"
    );
    served_under_current_keys(&away, folder).await;
    away.owner.refresh_keys(None).await.unwrap();
    let served = away.owner.summary(folder).await.unwrap();
    assert_eq!(
        away.owner.metadata(&served).unwrap().name().as_deref(),
        Some("Plans")
    );

    away.harness.stop().await;
}
