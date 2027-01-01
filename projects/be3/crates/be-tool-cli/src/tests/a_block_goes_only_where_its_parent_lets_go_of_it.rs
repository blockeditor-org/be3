use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use super::*;

/// A text a page lists by a link in it is the text's to let go of, which no type does by itself.
#[tokio::test]
async fn a_block_goes_only_where_its_parent_lets_go_of_it() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let peer = tracker.peer();
    let home = tracker.find("Tracker", |_| true).await.unwrap().id;
    let elsewhere = workspace(peer, "Elsewhere").await;
    let unfiled = be_block::unfiled(peer.organization(), peer.account());
    let (kind, blank) = (be_block::UNFILED_TYPE, BlockMetadata::default());
    peer.create_block(unfiled, kind, BlockParent::Root, &blank, false)
        .await
        .unwrap();
    let [page, named, unnamed] = [(); 3].map(|()| Uuid::now_v7());
    let parents = [
        (page, BlockParent::Block(home), "Page"),
        (named, BlockParent::Block(page), "Named"),
        (unnamed, BlockParent::Block(unfiled), "Unnamed"),
    ];
    for (block, parent, name) in parents {
        let metadata = BlockMetadata::named(name);
        peer.create_block(block, TextContent::CONTENT_TYPE, parent, &metadata, false)
            .await
            .unwrap();
    }
    let url = be_block_content::block_url::block_url("", peer.organization(), named);
    let link = format!("[Named]({url})");
    peer.save(page, &TextBlock::of(&link), None).await.unwrap();
    tracker.invalidate().await;

    for verb in ["delete".to_owned(), format!("move {elsewhere}")] {
        let refused = run(&tracker, &format!("{named} {verb}")).await;
        let refused = refused.expect_err("the page goes on naming it");
        assert!(refused.contains("does not let go of it"), "{refused}");
        tracker.invalidate().await;
        let entry = tracker.entry(named).await.unwrap();
        assert_eq!(entry.parent, BlockParent::Block(page));
        assert!(!entry.deleted);
        let listed = tracker.children(elsewhere).await.unwrap();
        assert!(listed.is_empty(), "nothing was done by halves: {listed:?}");
    }
    // An account's Unfiled holds its blocks without naming them.
    assert!(!tracker.entry(unnamed).await.unwrap().deleted);
    run(&tracker, &format!("{unnamed} delete")).await.unwrap();
    let entry = tracker.entry(unnamed).await.unwrap();
    assert_eq!(entry.parent, BlockParent::Detached);
    assert!(entry.deleted);

    let note = Uuid::now_v7();
    let metadata = BlockMetadata::named("Note");
    let into = BlockParent::Block(home);
    peer.create_block(note, TextContent::CONTENT_TYPE, into, &metadata, false)
        .await
        .unwrap();
    tracker.place(into, note).await.unwrap();
    let refused = run(&tracker, &format!("{note} move {page}")).await;
    let refused = refused.expect_err("a text lists no blocks people put in it");
    assert!(refused.contains("cannot list blocks"), "{refused}");
    tracker.invalidate().await;
    let entry = tracker.entry(note).await.unwrap();
    assert_eq!((entry.parent, entry.deleted), (into, false));
    let held = tracker.read::<WorkspaceContent>(home).await.unwrap();
    assert!(held.unwrap().references().contains(&note));
    harness.stop().await;
}
