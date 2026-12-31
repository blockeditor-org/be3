use super::*;
use be_block_content::{ChildChange, SEARCH_INDEX, be_block_model::BlockRef};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

fn note(workspace: Uuid, text: &str) -> Uuid {
    let block = Uuid::new_v4();
    create(
        block,
        TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(workspace),
        be_block_content::BlockMetadata::named("Note"),
        Some(TextBlock::of("").written()),
        false,
    );
    assert!(made(change_child(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        ChildChange::Add(block)
    )));
    open(block, TextContent::CONTENT_TYPE);
    type_text(block, 0, text);
    flush();
    block
}

#[test]
fn what_is_typed_is_found_through_the_workspaces_search_index() {
    let mut harness = Harness::relayed();
    harness.connect();
    let workspace = Uuid::new_v4();
    create(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Team"),
        None,
        false,
    );
    wait_until("knew the folder's type", |_| {
        is_known(WorkspaceContent::CONTENT_TYPE)
    });
    let apples = note(workspace, "apples and pears");
    let bananas = note(workspace, "bananas");
    finds_text("apples", &[apples]);
    finds_text("bananas", &[bananas]);
    finds_text("pea", &[apples]);
    // The mirror takes the index's name once its root's metadata is settled, which a search
    // over the index does not wait for.
    let index = crate::wait_until("named the workspace's search index", |shared| {
        shared
            .graph
            .get(workspace)?
            .metadata
            .get(&SEARCH_INDEX)
            .map(|BlockRef(index)| index)
    });

    replace(
        apples,
        TextContent::CONTENT_TYPE,
        TextBlock::of("cherries only").written(),
    );
    flush();
    finds_text("cherries", &[apples]);
    finds_text("apples", &[]);

    // Offline at the relay, so the stack cannot reconnect before this test lets it: the other
    // device writes the index while it is away.
    // What it indexed is on the server before it goes: a device cut off mid-publish is
    // another story (the other device then cannot read the index it left).
    wait_until("sent what it indexed", |shared| {
        shared.connected && shared.waiting == 0
    });
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    type_text(bananas, 0, "figs ");
    flush();
    finds_text("figs", &[bananas]);

    let other = Device::past_the_relay(&harness);
    let elderberries = other.index_note(workspace, index, "elderberries");
    harness.relay().offline(false);
    retry_now();
    wait_until("reconnected and sent what waited", |shared| {
        shared.connected && shared.waiting == 0
    });
    finds_text("elderberries", &[elderberries]);
    finds_text("figs", &[bananas]);
    finds_text("cherries", &[apples]);

    // A server that restarts: what this device indexes meanwhile reaches it once it is back.
    harness.stop_server();
    wait_until("noticed the server was gone again", |shared| {
        !shared.connected
    });
    type_text(bananas, 0, "grapes ");
    flush();
    finds_text("grapes", &[bananas]);
    harness.start_server();
    retry_now();
    wait_until("reconnected to the restarted server", |shared| {
        shared.connected && shared.waiting == 0
    });
    finds_text("grapes", &[bananas]);
    finds_text("elderberries", &[elderberries]);
}
