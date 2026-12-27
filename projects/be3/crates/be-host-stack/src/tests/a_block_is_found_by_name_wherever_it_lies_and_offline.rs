use super::*;

use be_block_graph::BlockParent;

/// Blocks another device made, which nothing here shows, are found by name, after a restart
/// without the server too; and what is renamed there is found by its new name at once.
#[test]
fn a_block_is_found_by_name_wherever_it_lies_and_offline() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let mut harness = Harness::start();
    let device = Device::online(&harness);
    let peer = std::sync::Arc::clone(&device.peer.borrow());
    let (folder, note) = device.runtime.block_on(async {
        let team = make_named(&peer, BlockParent::Root, "Team").await;
        let folder = make_named(&peer, BlockParent::Block(team), "Coast").await;
        let note = make_named(&peer, BlockParent::Block(folder), "Budget").await;
        (folder, note)
    });
    harness.connect();
    finds("budget coast", &["Team/Coast/Budget"]);
    assert_eq!(
        with_shared(|shared| shared.graph.get(note).is_none()),
        Some(true),
        "the graph lists no block for being named"
    );

    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    quit();
    harness.connect();
    finds("budget coast", &["Team/Coast/Budget"]);
    ask_for(vec![Query::Block(folder)]);
    wait_until("listed the folder", |shared| {
        shared.graph.get(folder).is_some()
    });
    set_name(folder, Some("Seaside".to_owned()));
    finds("budget", &["Team/Seaside/Budget"]);
}
