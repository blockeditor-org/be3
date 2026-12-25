use super::*;

/// A write answered as refused withdraws its commit, which may have been sent and taken, or set
/// aside, since: its head stays on it, or the edits in it would show nowhere.
#[tokio::test]
async fn a_commit_withdrawn_late_leaves_the_head_where_it_was_settled_or_set_aside() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let note = owner
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let before = owner.local_head(note);

    let Saved::Published(taken) = owner
        .save(note, &TextBlock::of("taken"), before)
        .await
        .unwrap()
    else {
        panic!("the edit was not taken");
    };
    owner.withdraw(note, taken, before).unwrap();
    assert_eq!(owner.local_head(note), Some(taken));

    // Set aside with its creation, all there is of the block is here.
    owner.detach();
    let made = owner
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let kept = owner.save(made, &TextBlock::of("kept"), None).await;
    let Saved::Kept(aside) = kept.unwrap() else {
        panic!("a save made offline was not kept");
    };
    assert!(owner.move_to_unsent(made, None).unwrap());
    owner.withdraw(made, aside, None).unwrap();
    assert_eq!(owner.local_head(made), Some(aside));

    harness.stop().await;
}
