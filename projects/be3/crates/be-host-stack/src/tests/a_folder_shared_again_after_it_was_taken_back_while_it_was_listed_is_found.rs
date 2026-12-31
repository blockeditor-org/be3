use super::*;

use std::sync::atomic::{AtomicBool, Ordering};

use be_block_graph::{Access, BlockParent};

/// The access to a folder ends as this device asks for all of it, and the server refuses to
/// list it: given back on the same connection, the folder is listed after all.
#[test]
fn a_folder_shared_again_after_it_was_taken_back_while_it_was_listed_is_found() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    let Sharer {
        peer,
        runtime,
        public,
        ..
    } = sharer(&harness);
    quit();
    let harness = harness.through_a_relay();
    let team = runtime.block_on(async {
        let team = make_named(&peer, BlockParent::Root, "Team").await;
        make_named(&peer, BlockParent::Block(team), "City").await;
        team
    });
    let grant = |access| {
        runtime
            .block_on(peer.share(team, harness.account, access, &public))
            .expect("the sharer changes the access");
    };
    grant(Access::View);

    let asked = std::sync::Arc::new(AtomicBool::new(false));
    let listing = std::sync::Arc::clone(&asked);
    harness
        .relay()
        .hold_requests_at(std::sync::Arc::new(move |method, args: &[u8]| {
            let lists = method == be_block_protocol::server::__args::SERVER_READ
                && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                    .is_some_and(|read| {
                        matches!(
                            read.query,
                            be_block_protocol::Query::Tree { entry, after, .. }
                                if entry == team && after.changed == 0
                        )
                    });
            listing.fetch_or(lists, Ordering::SeqCst);
            lists
        }));
    harness.start_in(peer.organization());
    wait_until("asked for the whole folder", |_| {
        asked.load(Ordering::SeqCst)
    });
    runtime
        .block_on(peer.grant(team, harness.account, Access::None))
        .expect("the sharer takes the access back");
    harness.relay().hold_requests(false);
    wait_until("let go of the folder", |shared| {
        let peer = shared.peer.as_ref().expect("the stack has its account");
        shared.connected && peer.known_summary(team).is_none()
    });
    grant(Access::View);
    finds("city", &["Team/City"]);
}
