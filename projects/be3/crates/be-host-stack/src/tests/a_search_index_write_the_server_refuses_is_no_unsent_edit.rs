use super::*;
use be_block_graph::{Access, BlockParent};
use be_type_text::{TextBlock, TextContent};

use crate::search::SearchAsk;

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

/// Only the note is listed as not sent, and once it is restored it is found as it was before.
#[test]
fn a_search_index_write_the_server_refuses_is_no_unsent_edit() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, true);
    let workspace = shared.block;
    let note = |text: &str| {
        let block = Uuid::new_v4();
        create(
            block,
            TextContent::CONTENT_TYPE,
            BlockParent::Block(workspace),
            be_block_content::BlockMetadata::named("Note"),
            Some(TextBlock::of(text).written()),
            false,
        );
        block
    };
    note("quinces");
    finds("quinces", 1);
    shared.heard(Access::Edit);

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let written = note("medlars");
    finds("medlars", 1);
    shared.grant(Access::View);
    harness.relay().offline(false);
    retry_now();
    shared.heard(Access::View);
    let listed = crate::wait_until("set the edits made meanwhile aside", |held| {
        let listed: Vec<Uuid> = held.unsent.iter().map(|unsent| unsent.block).collect();
        (!listed.is_empty()).then_some(listed)
    });
    assert_eq!(listed, [written]);
    let told = crate::wait_until("told of the note", |held| held.sync_error.clone());
    assert!(
        told.contains("You may no longer make “Note”"),
        "told of the index: {told}"
    );

    shared.grant(Access::Edit);
    shared.heard(Access::Edit);
    crate::restore_unsent(written);
    finds("medlars", 1);
    finds("quinces", 1);
}
