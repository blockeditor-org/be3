use super::*;
use be_block_content::ChildChange;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use crate::search::SearchAsk;

/// Waits until a search for `text` finds `block`, everything queued indexed.
fn finds(text: &str, block: Uuid) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?}"), |shared| {
        let answer = shared.search.answer(&ask)?;
        let found: Vec<Uuid> = answer.hits.iter().map(|hit| hit.block).collect();
        (answer.complete && found == [block]).then_some(())
    });
}

/// A text saved in parts is searched a part at a time (`TextBlock::search_text_in`): an edit in
/// the middle reads that part again, and words in the parts it left are still found, from the
/// text the index kept.
#[test]
fn a_long_text_is_found_by_every_part_after_an_edit_reads_one() {
    let harness = Harness::start();
    start(Config {
        local: true,
        server_url: String::new(),
        organization: Uuid::now_v7(),
        ..harness.config(harness.directory.join("local"))
    });
    let workspace = Uuid::new_v4();
    create(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Orchard"),
        None,
        false,
    );
    wait_until("knew the folder's type", |_| {
        is_known(WorkspaceContent::CONTENT_TYPE)
    });
    let filler = "rows of trees stand along the wall of the old garden\n".repeat(6_000);
    let half = filler.len() / 2;
    let text = format!("Quinces first\n{filler}medlars last\n");
    let note = Uuid::new_v4();
    create(
        note,
        TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(workspace),
        be_block_content::BlockMetadata::named("Notes"),
        Some(TextBlock::of(&text).encode()),
        false,
    );
    assert!(made(change_child(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        ChildChange::Add(note)
    )));
    flush();
    finds("quinces", note);
    finds("medlars", note);
    open(note, TextContent::CONTENT_TYPE);
    type_text(note, half, " loquats ");
    flush();
    finds("loquats", note);
    finds("quinces", note);
    finds("medlars", note);
}
