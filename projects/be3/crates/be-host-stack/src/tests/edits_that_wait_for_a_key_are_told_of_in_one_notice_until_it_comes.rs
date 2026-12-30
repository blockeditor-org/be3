use be_block_type_host::Host as _;

use super::*;
use crate::worker::Shared;

/// Edits that waited too long for a key are told of by their block's name, those of several blocks
/// at once in one notice, and in the menu until the key of each came.
#[test]
fn edits_that_wait_for_a_key_are_told_of_in_one_notice_until_it_comes() {
    let harness = Harness::start();
    harness.connect();
    let blocks = ["Plan", "Map", "List"].map(|name| {
        let block = Uuid::new_v4();
        create(
            block,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named(name),
            None,
            false,
        );
        block
    });
    flush_and_send();
    let peer = crate::wait_until("has its peer", |held| held.peer.clone());
    let shared = {
        let held = crate::stack().lock().unwrap();
        std::sync::Arc::clone(&held.as_ref().expect("the stack runs").shared)
    };
    let waits = |named: &str| {
        format!(
            "What you changed in {named} waits on this device, as its new key has not arrived yet."
        )
    };
    let menu = || crate::with_seen(|seen| seen.sync_error.clone()).flatten();

    Shared::keys_late(&peer, &shared, &blocks[..1]);
    assert_eq!(notices_about(""), [waits("“Plan”")]);
    wait_until("the menu says so", |_| menu() == Some(waits("“Plan”")));
    be_host_base::notices::clear();
    Shared::keys_late(&peer, &shared, &blocks[1..]);
    assert_eq!(
        notices_about(""),
        [
            "What you changed in 2 files waits on this device, as their new keys have not arrived yet."
        ]
    );

    for (at, block) in blocks.into_iter().enumerate() {
        // Whatever else is sent meanwhile.
        set_name(block, Some(format!("Renamed {at}")));
        flush_and_send();
        wait_until("the menu says it of what waits", |held| {
            held.sync_error.is_some()
        });
        Shared::key_came(&shared, block);
    }
    wait_until("says nothing more of it", |held| held.sync_error.is_none());
}
