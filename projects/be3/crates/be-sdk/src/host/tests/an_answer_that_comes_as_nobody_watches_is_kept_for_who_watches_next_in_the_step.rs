use super::*;
use crate::{BlockHistory, BlockQuery, BlockSize, Search, SearchResults};

/// Hands `host` an answer for each kind of watch that is counted.
fn answer(host: &EditorHost, block: Uuid, query: BlockQuery, search: &Search) {
    host.set_blocks(query, Vec::new());
    let size = BlockSize {
        block_id: block,
        own: 1,
        tree: 2,
    };
    host.set_sizes(query, [size]);
    host.set_history(block, BlockHistory::default());
    host.set_head(block, Ok(None));
    host.set_search(search.clone(), SearchResults::default());
}

/// The host's own watch stays open while the step lasts, so it does not say its answer again to
/// who watches next.
#[test]
fn an_answer_that_comes_as_nobody_watches_is_kept_for_who_watches_next_in_the_step() {
    let host = EditorHost::default();
    let block = Uuid::new_v4();
    let query = BlockQuery::Children(block);
    let search = Search {
        text: "notes".to_owned(),
        within: None,
    };
    let step = || {
        host.take_block_subjects();
        host.take_search_watch();
    };
    let watch = || {
        (
            host.graph().watch(query),
            host.graph().watch_sizes(query),
            host.watch_history(block),
            host.watch_head(block),
            host.watch_search(search.clone()),
        )
    };

    drop(watch());
    answer(&host, block, query, &search);
    let watched = watch();
    step();
    assert!(watched.0.read().is_ok(), "the blocks");
    assert!(watched.1.of(block).is_ok(), "the sizes");
    assert!(host.history(block).is_some(), "the history");
    assert!(host.head(block).is_some(), "the head");
    assert!(host.search(&search).is_some(), "the search");

    drop(watched);
    step();
    answer(&host, block, query, &search);
    step();
    let watched = watch();
    assert!(watched.1.of(block).is_err(), "no old sizes");
    assert!(host.history(block).is_none(), "no old history");
    assert!(host.head(block).is_none(), "no old head");
    assert!(host.search(&search).is_none(), "no old search");
}
