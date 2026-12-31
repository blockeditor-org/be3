use super::*;
use be_block_content::{SEARCH_INDEX, be_block_model::BlockRef};
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::{FolderContent, WorkspaceContent};

use crate::search::SearchAsk;

fn made(content_type: Uuid, parent: BlockParent, name: &str, text: Option<&str>) -> Uuid {
    let block = Uuid::new_v4();
    let content = text.map(|text| TextBlock::of(text).written());
    let metadata = be_block_content::BlockMetadata::named(name);
    create(block, content_type, parent, metadata, content, false);
    block
}

/// Waits until a search for `text` answers with one block, every queued edit indexed.
fn finds(text: &str) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?}"), |shared| {
        let answer = shared.search.answer(&ask)?;
        (answer.complete && answer.hits.len() == 1).then_some(())
    });
}

/// Everyone in a workspace reads what its index holds, so what is typed in a block on its way
/// there waits until the server took the move; what moves within its workspace waits for nothing.
#[test]
fn a_note_typed_in_while_its_move_waits_is_indexed_only_where_the_server_has_it() {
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
    let (orchard, meadow, cellar) = (
        folder("Orchard", team),
        folder("Meadow", team),
        folder("Cellar", crew),
    );
    let within = BlockParent::Block(orchard);
    let note = made(TextContent::CONTENT_TYPE, within, "Note", Some("quinces"));
    finds("quinces");
    let index = crate::wait_until("named the index of Crew", |shared| {
        let BlockRef(index) = shared.graph.get(crew)?.metadata.get(&SEARCH_INDEX)?;
        (shared.connected && shared.waiting == 0).then_some(index)
    });
    open(note, TextContent::CONTENT_TYPE);

    // The server refuses the move, as another device puts the one under the other meanwhile.
    let other = Device::past_the_relay(&harness);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let ours = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("a peer");
    let held = || {
        let entries = crate::search::entries(&ours, index, note);
        other.runtime.block_on(entries).len()
    };
    let peer = other.peer.borrow().clone();
    other
        .runtime
        .block_on(peer.set_parent(cellar, BlockParent::Block(orchard)))
        .expect("the other device moves it");
    set_parent(orchard, BlockParent::Block(meadow));
    type_text(note, 0, "medlars ");
    flush();
    finds("medlars");
    set_parent(orchard, BlockParent::Block(cellar));
    type_text(note, 0, "damsons ");
    flush();
    crate::wait_until("held back what was typed", |shared| {
        shared.search.waits_to_be_placed(orchard).then_some(())
    });
    harness.relay().offline(false);
    crate::wait_until("the server refused the move", |shared| {
        let parent = shared.graph.get(orchard)?.parent;
        let settled = shared.connected && shared.waiting == 0;
        (settled && parent == Some(BlockParent::Block(meadow))).then_some(())
    });
    finds("damsons");
    assert_eq!(held(), 0, "the index of Crew holds nothing of the note");

    // One the server takes is indexed where it went.
    harness.relay().offline(true);
    wait_until("noticed the server was gone again", |shared| {
        !shared.connected
    });
    set_parent(note, BlockParent::Block(crew));
    type_text(note, 0, "sloes ");
    flush();
    crate::wait_until("held back the note", |shared| {
        shared.search.waits_to_be_placed(note).then_some(())
    });
    assert_eq!(held(), 0);
    harness.relay().offline(false);
    finds("sloes");
    assert_eq!(held(), 1);
}
