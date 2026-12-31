use super::*;
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::{FolderContent, WorkspaceContent};

use crate::search::{SearchAsk, held_blocks};

fn made(content_type: Uuid, parent: BlockParent, name: &str, text: Option<&str>) -> Uuid {
    let block = Uuid::new_v4();
    let content = text.map(|text| TextBlock::of(text).written());
    let metadata = be_block_content::BlockMetadata::named(name);
    create(block, content_type, parent, metadata, content, false);
    block
}

/// Waits until every queued edit is indexed, and answers how many blocks were written to an index.
fn indexed() -> usize {
    let ask = SearchAsk {
        text: "quinces".to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until("found the note", |shared| {
        let answer = shared.search.answer(&ask)?;
        let sent = shared.connected && shared.waiting == 0;
        (sent && answer.complete && answer.hits.len() == 1).then_some(shared.search.blocks_written)
    })
}

/// A mirror shows a move before it is taken, so what it holds meanwhile could be written to the
/// index of a workspace the block never came to, for everyone in it.
#[test]
fn a_move_that_is_refused_indexes_nothing() {
    let harness = Harness::relayed();
    harness.connect();
    let workspace = |name| {
        made(
            WorkspaceContent::CONTENT_TYPE,
            BlockParent::Root,
            name,
            None,
        )
    };
    let (team, crew) = (workspace("Team"), workspace("Crew"));
    let folder = |name, within| {
        let within = BlockParent::Block(within);
        made(FolderContent::CONTENT_TYPE, within, name, None)
    };
    let orchard = folder("Orchard", team);
    let inner = folder("Inner", orchard);
    let cellar = folder("Cellar", crew);
    let within = BlockParent::Block(inner);
    let note = made(TextContent::CONTENT_TYPE, within, "Note", Some("quinces"));
    let before = indexed();
    let back = |what: &str| {
        crate::wait_until(what, |shared| {
            let parent = shared.graph.get(orchard)?.parent;
            let settled = shared.connected && shared.waiting == 0;
            (settled && parent == Some(BlockParent::Block(team))).then_some(())
        });
    };

    set_parent(orchard, within);
    back("its own descendant is refused here");
    assert_eq!(indexed(), before);

    // Refused by the server, as another device put the one under the other meanwhile.
    let other = Device::past_the_relay(&harness);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let peer = other.peer.borrow().clone();
    other
        .runtime
        .block_on(peer.set_parent(cellar, BlockParent::Block(orchard)))
        .expect("the other device moves it");
    set_parent(orchard, BlockParent::Block(cellar));
    wait_until("kept the move", |shared| shared.waiting > 0);
    harness.relay().offline(false);
    back("the server refused the move");
    indexed();
    // Not by how many blocks were written: the cellar did move, so Team's index may take it.
    let (peer, index) = with_shared(|shared| (shared.peer.clone(), index_named(shared, crew)))
        .expect("the stack runs");
    let (peer, index) = peer.zip(index).expect("Crew has an index");
    let refused = [orchard, inner, note];
    let held = runtime().block_on(held_blocks(&peer, index, &refused));
    assert_eq!(held, Vec::<Uuid>::new());
}
