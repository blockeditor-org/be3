use super::*;

use std::sync::atomic::{AtomicBool, Ordering};

use be_block_graph::BlockParent;

/// The device hears that a block left its tree, but its connection goes as it asks where to: it
/// asks again on the next one.
#[test]
fn a_block_deleted_as_the_connection_went_is_not_found_once_it_is_back() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::relayed();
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
    is_listed(team);

    let asked = std::sync::Arc::new(AtomicBool::new(false));
    let cut = std::sync::Arc::clone(&asked);
    harness
        .relay()
        .refuse(Some(std::sync::Arc::new(move |method, args: &[u8]| {
            let asks = method == be_block_protocol::server::__args::SERVER_READ
                && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                    .is_some_and(|read| {
                        matches!(
                            read.query,
                            be_block_protocol::Query::Blocks { blocks, .. }
                                if blocks.contains(&plan)
                        )
                    });
            cut.fetch_or(asks, Ordering::SeqCst);
            asks
        })));
    device
        .runtime
        .block_on(peer.set_parent(plan, BlockParent::Detached))
        .expect("the other device deletes the block");
    wait_until("asked where the block went", |_| {
        asked.load(Ordering::SeqCst)
    });
    wait_until("noticed the connection went", |shared| !shared.connected);
    harness.relay().refuse(None);
    retry_now();
    finds("plan", &["Team/Plan kept"]);
}
