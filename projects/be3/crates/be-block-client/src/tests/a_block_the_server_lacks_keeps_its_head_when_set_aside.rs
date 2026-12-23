use super::*;

/// All there is of a block made offline is on this device, so when it is set aside with its
/// creation its head stays, and it still opens here, before it is restored and after.
#[tokio::test]
async fn a_block_the_server_lacks_keeps_its_head_when_set_aside() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    owner.detach();
    let note = owner
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let Saved::Kept(head) = owner
        .save(note, &TextBlock::of("made offline"), None)
        .await
        .unwrap()
    else {
        panic!("a save made offline was not kept");
    };
    assert!(owner.move_to_unsent(note, None).unwrap());
    assert_eq!(owner.local_head(note), Some(head));
    assert_eq!(text(&owner, note).await, "made offline");
    owner.restore_unsent(note).unwrap();
    assert_eq!(owner.local_head(note), Some(head));

    harness.stop().await;
}
