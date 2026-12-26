use super::*;

/// Another device made and indexed all there is, and nothing is open here, so no block's timer
/// wakes the worker: each pass of the catch-up that finds a note in the index has the next one
/// follow it, up to the one that settles the index.
#[test]
fn a_catch_up_of_blocks_all_indexed_already_ends_with_nothing_else_to_wake_it() {
    let harness = Harness::start().on_manual_clock();
    let other = Device::online(&harness);
    let (workspace, index) = other.index_workspace();
    for text in ["quinces", "medlars", "damsons", "sloes"] {
        other.index_note(workspace, index, text);
    }
    harness.connect();
    crate::want(Owner::Host, vec![crate::graph::Query::Roots]);
    wait_until("settled the index", |shared| {
        shared.search.settled_at.contains_key(&index) && shared.search.indexed()
    });
}
