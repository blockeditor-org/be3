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
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?} {count} times"), |shared| {
        let answer = shared.search.answer(&ask)?;
        (answer.complete && answer.hits.len() == count).then_some(())
    });
}

/// Brought in where it stays, or detached and placed after, as an app that asks for a block
/// file does.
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

    let (copy, _) = import(&file, BlockParent::Detached, None).expect("the file imports");
    flush_and_send();
    set_parent(copy, within);
    finds("quinces", 3);
}
