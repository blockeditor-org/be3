use super::*;

use be_block_protocol::ErrorCode;

/// A note made offline under the id of one someone else made meanwhile is set aside, and the
/// server has theirs. A new epoch of the workspace gives theirs its keys as any block there,
/// though what was made here waits to be discarded.
#[tokio::test]
async fn a_renewal_covers_a_block_set_aside_as_someone_elses() {
    let away = Away::start().await;
    let device = away.device();
    let note = note_offline(&device, "written while away", away.team).await;
    away.owner
        .create_with_id::<TextContent>(note, BlockParent::Block(away.team))
        .await
        .unwrap();
    away.owner
        .save(note, &TextBlock::of("theirs"), None)
        .await
        .unwrap();
    away.back(&device).await;
    let drained = device.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::SetAside {
            block: note,
            why: crate::Aside::Refused(ErrorCode::BlockAlreadyExists)
        }),
        "{drained:?}"
    );
    away.outdate().await;
    away.back(&device).await;

    renew(&away, &device).await;
    assert_eq!(device.unsent().len(), 1, "it still waits to be discarded");
    let reader = away.harness.second(&away.owner).await;
    reader.refresh_keys(None).await.unwrap();
    assert_eq!(text(&reader, note).await, "theirs");

    // Let go of, what was made here takes none of their keys with it.
    assert_eq!(device.discard_unsent(note).unwrap(), [note]);
    let head = away.owner.summary(note).await.unwrap().head;
    let saved = device
        .save(note, &TextBlock::of("theirs, and ours"), head)
        .await;
    assert!(matches!(saved, Ok(Saved::Published(_))), "{saved:?}");
    assert_eq!(text(&reader, note).await, "theirs, and ours");

    away.harness.stop().await;
}
