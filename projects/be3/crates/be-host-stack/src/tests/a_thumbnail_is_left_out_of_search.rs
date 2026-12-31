use super::*;
use be_block_content::ChildChange;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use crate::search::SearchAsk;

fn finds(text: &str, blocks: &[Uuid]) {
    let ask = SearchAsk {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {text:?} in what it should"), |shared| {
        let answer = shared.search.answer(&ask)?;
        let found: Vec<Uuid> = answer.hits.iter().map(|hit| hit.block_id).collect();
        (answer.complete && found == blocks).then_some(())
    });
}

/// A thumbnail is a block of its own under the block it pictures, but no file anyone looks
/// for: search leaves it out, even named like one.
#[test]
fn a_thumbnail_is_left_out_of_search() {
    let harness = Harness::start();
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
    let note = Uuid::new_v4();
    create(
        note,
        TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(workspace),
        be_block_content::BlockMetadata::named("Packing list"),
        Some(TextBlock::of("").written()),
        false,
    );
    assert!(made(change_child(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        ChildChange::Add(note)
    )));
    let thumbnail = Uuid::new_v4();
    create(
        thumbnail,
        be_block_graph::THUMBNAIL_TYPE,
        be_block_graph::BlockParent::Block(note),
        be_block_content::BlockMetadata::named("Packing picture"),
        None,
        false,
    );
    flush();
    finds("packing", &[note]);
    finds("picture", &[]);
}
