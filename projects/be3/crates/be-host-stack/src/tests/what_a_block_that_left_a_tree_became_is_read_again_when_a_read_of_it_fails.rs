use super::*;
use be_type_workspace::WorkspaceContent;

use be_block_content::block_url::block_url;
use be_type_text::{TextBlock, TextContent};

#[test]
fn what_a_block_that_left_a_tree_became_is_read_again_when_a_read_of_it_fails() {
    let harness = Harness::relayed();
    let sharer = Someone::register(
        harness.server.directory(),
        &harness.url,
        "sharer@example.com",
        "Sharer",
    );
    let personal = harness.connect_personal();
    let code = made_link(None);
    let runtime = runtime();
    let peer = runtime.block_on(sharer.peer(&harness.url, personal));
    runtime
        .block_on(be_block_client::contacts::accept_link(
            &peer.connection(),
            &sharer.phrase.secret(),
            &sharer.me().card(),
            &code,
            be_block_client::contacts::Expected::Contact,
            &Default::default(),
        ))
        .expect("the sharer accepts the link");
    runtime
        .block_on(peer.refresh_contacts())
        .expect("the sharer lists its contacts");
    let public = peer
        .verified_identity(harness.account)
        .expect("the sharer verified this account through the link");

    let workspace = |name: &'static str| {
        let peer = &peer;
        async move {
            peer.create_block(
                Uuid::now_v7(),
                WorkspaceContent::CONTENT_TYPE,
                be_block_graph::BlockParent::Root,
                &be_block_content::BlockMetadata::named(name),
                false,
            )
            .await
            .unwrap()
            .id
        }
    };
    let (space, hidden, deeper, linking, linked) = runtime.block_on(async {
        let space = workspace("Shared").await;
        let hidden = workspace("Hidden").await;
        let deeper = workspace("Deeper").await;
        let inside = be_block_graph::BlockParent::Block(space);
        let linked = peer.create::<TextContent>(inside).await.unwrap();
        peer.save(linked, &TextBlock::of("Plan"), None)
            .await
            .unwrap();
        let linking = peer.create::<TextContent>(inside).await.unwrap();
        let url = block_url("https://example.com/", personal, linked);
        peer.save(linking, &TextBlock::of(&format!("See {url}")), None)
            .await
            .unwrap();
        peer.share(
            space,
            harness.account,
            be_block_graph::Access::View,
            &public,
        )
        .await
        .unwrap();
        (space, hidden, deeper, linking, linked)
    });

    ask_for(vec![Query::Children(space), Query::References(linking)]);
    wait_until("showed the folder and what links inside it", |held| {
        held.graph.get(linked).is_some_and(|node| {
            node.access.can_view() && node.parent == Some(be_block_graph::BlockParent::Block(space))
        }) && held
            .graph
            .get(linking)
            .is_some_and(|node| node.refers_to(linked) == Some(true))
    });

    // Of the reads of the block after the move, the first (where it went) and the third (the one
    // that follows it as one this account may only know exists) fail.
    let reads = std::sync::atomic::AtomicUsize::new(0);
    harness.server.fail_reads(Some(Arc::new(move |query| {
        matches!(query, be_block_protocol::Query::Blocks { blocks, .. } if blocks.contains(&linked))
            && matches!(
                reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
                0 | 2
            )
    })));
    let moved = |to| {
        let to = be_block_graph::BlockParent::Block(to);
        runtime.block_on(peer.set_parent(linked, to)).unwrap();
    };
    moved(hidden);
    wait_until("knew the linked block only exists, still linked", |held| {
        held.graph
            .get(linked)
            .is_some_and(|node| node.access == be_block_graph::Access::KnowExists)
    });
    wait_until("read and followed it in the end", |held| {
        !held.graph.asking() && !held.graph.asks_again()
    });
    let changed = || with_shared(|held| held.graph.get(linked).map(|node| node.changed)).flatten();
    let before = changed();
    moved(deeper);
    wait_until("heard of its next change", |held| {
        held.graph.get(linked).map(|node| node.changed) > before
    });
}
