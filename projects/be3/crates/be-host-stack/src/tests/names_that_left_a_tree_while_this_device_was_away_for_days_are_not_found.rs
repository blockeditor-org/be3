use super::*;

use be_block_graph::BlockParent;

/// The server forgets what left a tree after a day: a device away longer lists the whole tree
/// again, and lets go of what is not in it.
#[test]
fn names_that_left_a_tree_while_this_device_was_away_for_days_are_not_found() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    let device = Device::online(&harness);
    let peer = std::sync::Arc::clone(&device.peer.borrow());
    let (team, plan) = device.runtime.block_on(async {
        let team = make_named(&peer, BlockParent::Root, "Team").await;
        make_named(&peer, BlockParent::Block(team), "Plan kept").await;
        let plan = make_named(&peer, BlockParent::Block(team), "Plan deleted").await;
        (team, plan)
    });
    harness.connect();
    finds("plan", &["Team/Plan deleted", "Team/Plan kept"]);
    let days = 3 * be_block_protocol::DEPARTURES_KEPT;
    with_shared(|shared| {
        let peer = shared.peer.as_ref().expect("the stack is connected");
        let mut through = peer.listed_through(team).expect("the tree is listed");
        through.at -= days;
        peer.set_listed_through(team, Some(through))
            .expect("the device keeps it");
    });
    quit();

    device
        .runtime
        .block_on(peer.set_parent(plan, BlockParent::Detached))
        .expect("the other device deletes the block");
    rusqlite::Connection::open(harness.server.directory().join("metadata.sqlite"))
        .and_then(|database| {
            database.busy_timeout(Duration::from_secs(10))?;
            database.execute_batch("DELETE FROM block_departures")
        })
        .expect("the server forgets what left the tree");
    harness.connect();
    finds("plan", &["Team/Plan kept"]);
}
