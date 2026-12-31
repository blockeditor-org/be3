use be_sdk_api::blocks::{BlockSubject, BlockValue};

use super::*;
use crate::{BlockHistory, BlockQuery, BlockSize, Search, SearchResults};

/// Hands `host` an answer for each kind of watch that is counted.
fn answer(host: &Host, block: Uuid, query: BlockQuery, search: &Search) {
    host.set_blocks(query, Vec::new());
    let size = BlockSize {
        block_id: block,
        own: 1,
        tree: 2,
    };
    host.set_sizes(query, [size]);
    host.answer(
        BlockSubject::History(block),
        BlockValue::History(BlockHistory::default()),
    );
    host.answer(BlockSubject::Head(block), BlockValue::Head(Ok(None)));
    host.set_search(search.clone(), SearchResults::default());
}

/// The host's own watch stays open while the step lasts, so it does not say its answer again to
/// who watches next.
#[test]
fn an_answer_that_comes_as_nobody_watches_is_kept_for_who_watches_next_in_the_step() {
    let host = Host::default();
    let owner = crate::testing::open(&host, Uuid::nil());
    let editor = *owner;
    let block = Uuid::new_v4();
    let query = BlockQuery::Children(block);
    let search = Search {
        text: "notes".to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    let step = || {
        host.take_block_subjects();
        host.take_search_watch();
    };
    let watch = || {
        (
            editor.blocks(query),
            editor.block_size(query, block),
            editor.history(block),
            editor.stored_head(block),
            editor.search(search.clone()),
        )
    };

    drop(watch());
    answer(&host, block, query, &search);
    let watched = watch();
    step();
    assert!(watched.0.current().is_ok(), "the blocks");
    assert!(watched.1.current().is_ok(), "the size");
    assert!(watched.2.current().is_some(), "the history");
    assert!(watched.3.current().is_ok(), "the head");
    assert!(watched.4.current().is_some(), "the search");

    drop(watched);
    step();
    answer(&host, block, query, &search);
    step();
    let watched = watch();
    assert!(watched.1.current().is_err(), "no old size");
    assert!(watched.2.current().is_none(), "no old history");
    assert!(watched.3.current().is_err(), "no old head");
    assert!(watched.4.current().is_none(), "no old search");
}
