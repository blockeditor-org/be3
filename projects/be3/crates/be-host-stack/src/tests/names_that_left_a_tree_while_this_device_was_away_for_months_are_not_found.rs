use super::*;

use be_block_graph::BlockParent;

/// The server forgets what left a tree after a month: a device away longer lists the whole tree
/// again, and lets go of what is not in it, whether it ran meanwhile or not.
#[test]
fn names_that_left_a_tree_while_this_device_was_away_for_months_are_not_found() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    let device = Device::online(&harness);
    let harness = harness.through_a_relay();
    let peer = std::sync::Arc::clone(&device.peer.borrow());
    let (team, first, second) = device.runtime.block_on(async {
        let team = make_named(&peer, BlockParent::Root, "Team").await;
        make_named(&peer, BlockParent::Block(team), "Plan kept").await;
        let first = make_named(&peer, BlockParent::Block(team), "Plan one").await;
        let second = make_named(&peer, BlockParent::Block(team), "Plan two").await;
        (team, first, second)
    });
    let deleted_and_forgotten = |block| {
        device
            .runtime
            .block_on(peer.set_parent(block, BlockParent::Detached))
            .expect("the other device deletes the block");
        rusqlite::Connection::open(harness.server.directory().join("metadata.sqlite"))
            .and_then(|database| {
                database.busy_timeout(Duration::from_secs(10))?;
                database.execute_batch("DELETE FROM block_departures")
            })
            .expect("the server forgets what left the tree");
    };
    let away_for_months = || {
        with_shared(|shared| {
            let peer = shared.peer.as_ref().expect("the stack has its account");
            let mut through = peer.listed_through(team).expect("the tree is listed");
            through.at -= 3 * be_block_protocol::DEPARTURES_KEPT;
            peer.set_listed_through(team, Some(through))
                .expect("the device keeps it");
        });
    };
    harness.connect();
    finds(
        "plan",
        &["Team/Plan kept", "Team/Plan one", "Team/Plan two"],
    );
    is_listed(team);

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    away_for_months();
    deleted_and_forgotten(first);
    harness.relay().offline(false);
    retry_now();
    finds("plan", &["Team/Plan kept", "Team/Plan two"]);
    is_listed(team);

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    away_for_months();
    quit();
    deleted_and_forgotten(second);
    harness.relay().offline(false);
    harness.connect();
    finds("plan", &["Team/Plan kept"]);
}
