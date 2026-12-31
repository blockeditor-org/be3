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
    let (team, block) = device.runtime.block_on(async {
        let named = be_block_content::BlockMetadata::named("Team");
        let (team, workspace) = (Uuid::now_v7(), be_block::WORKSPACE_TYPE);
        peer.create_block(team, workspace, BlockParent::Root, &named, false)
            .await
            .expect("the server takes the workspace");
        let budget = make_named(&peer, BlockParent::Block(team), "Budget").await;
        (team, budget)
    });
    harness.connect();
    let ask = SearchAsk {
        text: "budg".to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    told(&ask, &["Budget"]);
    let parent = |ask: &SearchAsk| searched(ask).and_then(|found| found.names[0].parent);
    assert_eq!(parent(&ask), Some(be_sdk_api::BlockParent::Block(team)));
    want(Owner::Host, vec![Query::Block(block)]);
    wait_until("listed the block", |shared| {
        shared.graph.get(block).is_some()
    });
    set_name(block, Some("Budgets of old".to_owned()));
    told(&ask, &["Budgets of old"]);
    set_name(block, Some("Costs".to_owned()));
    told(&ask, &[]);
    let unfiled = crate::unfiled().expect("signed in");
    let nameless = be_block_content::BlockMetadata::default();
    let (kind, top) = (be_block::UNFILED_TYPE, BlockParent::Root);
    create(unfiled, kind, top, nameless, None, false);
    let loose = be_block_content::BlockMetadata::named("Loose");
    let (kind, into) = (Uuid::from_u128(7), BlockParent::Block(unfiled));
    create(Uuid::now_v7(), kind, into, loose, None, false);
    let ask = SearchAsk {
        text: "loose".to_owned(),
        ..ask
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    told(&ask, &["Loose"]);
    assert_eq!(parent(&ask), Some(be_sdk_api::BlockParent::Unfiled));
}
