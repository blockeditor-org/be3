use super::*;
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

/// Waits until a search for `text` answers with `count` blocks, every queued edit indexed.
fn finds(text: &str, count: usize) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?} {count} times"), |shared| {
        let answer = shared.search.answer(&ask)?;
        (answer.complete && answer.hits.len() == count).then_some(())
    });
}

/// Brought in where it stays, or detached and placed after, as an app that asks for a block
/// file does, by this device or another.
#[test]
fn what_is_imported_is_found_by_search() {
    let harness = Harness::start();
    harness.connect();
    let workspace = made(
        WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        "Team",
        None,
    );
    let within = BlockParent::Block(workspace);
    let folder = made(FolderContent::CONTENT_TYPE, within, "Orchard", None);
    let holder = BlockParent::Block(folder);
    made(
        TextContent::CONTENT_TYPE,
        holder,
        "Note",
        Some("quinces and medlars"),
    );
    finds("quinces", 1);

    let (sender, exported) = std::sync::mpsc::channel();
    export(folder, move |file| {
        let _ = sender.send(file);
    });
    let (_, file) = exported
        .recv()
        .expect("the export answers")
        .expect("the export succeeds");

    import(&file, within, None).expect("the file imports");
    finds("quinces", 2);

    let other = Device::online(&harness);
    want(Owner::Host, vec![Query::Children(workspace)]);
    for by_another in [false, true] {
        let (copy, _) = import(&file, BlockParent::Detached, None).expect("the file imports");
        // Looked at while it is detached, so it is its going into the workspace that queues it.
        crate::wait_until("the copy waits to be placed", |shared| {
            let sent = shared.connected && shared.waiting == 0;
            (sent && shared.search.waits_to_be_placed(copy)).then_some(())
        });
        match by_another {
            false => set_parent(copy, within),
            true => {
                let peer = other.peer.borrow().clone();
                other.runtime.block_on(async {
                    let keys = peer.refresh_keys(None).await;
                    keys.expect("the other device is sent the keys");
                    let placed = peer.set_parent(copy, within).await;
                    placed.expect("the other device places it");
                });
            }
        }
        finds("quinces", 3 + usize::from(by_another));
    }
}
