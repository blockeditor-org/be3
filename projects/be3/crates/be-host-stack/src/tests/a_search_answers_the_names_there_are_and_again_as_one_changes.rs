use super::*;

use be_block_graph::BlockParent;

/// Waits until the page is told the search for `ask` finds blocks named `names`, all there are.
fn told(ask: &SearchAsk, names: &[&str]) {
    wait_until(&format!("told of {names:?}"), |_| {
        searched(ask).is_some_and(|found| {
            let named: Vec<&str> = found.names.iter().map(|block| &*block.name).collect();
            !found.listing && named == names
        })
    });
}

#[test]
fn a_search_answers_the_names_there_are_and_again_as_one_changes() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    let device = Device::online(&harness);
    let peer = std::sync::Arc::clone(&device.peer.borrow());
    let block = device.runtime.block_on(async {
        let named = be_block_content::BlockMetadata::named("Team");
        let (team, workspace) = (Uuid::now_v7(), be_block::WORKSPACE_TYPE);
        peer.create_block(team, workspace, BlockParent::Root, &named, false)
            .await
            .expect("the server takes the workspace");
        make_named(&peer, BlockParent::Block(team), "Budget").await
    });
    harness.connect();
    let ask = SearchAsk {
        text: "budg".to_owned(),
        within: None,
        types: Vec::new(),
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    told(&ask, &["Budget"]);
    want(Owner::Host, vec![Query::Block(block)]);
    wait_until("listed the block", |shared| {
        shared.graph.get(block).is_some()
    });
    set_name(block, Some("Budgets of old".to_owned()));
    told(&ask, &["Budgets of old"]);
    set_name(block, Some("Costs".to_owned()));
    told(&ask, &[]);
}
