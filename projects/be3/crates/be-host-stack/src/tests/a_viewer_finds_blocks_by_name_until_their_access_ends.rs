use super::*;

use be_block_graph::{Access, BlockParent};

/// What someone else shared to view is found by name without being shown, and as they rename,
/// move and delete it, and take the access back.
#[test]
fn a_viewer_finds_blocks_by_name_until_their_access_ends() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    let Sharer {
        peer,
        runtime,
        public,
        ..
    } = sharer(&harness);
    let on = |parent| BlockParent::Block(parent);
    let (team, coast, city, budget) = runtime.block_on(async {
        let team = make_named(&peer, BlockParent::Root, "Team").await;
        let coast = make_named(&peer, on(team), "Coast").await;
        let city = make_named(&peer, on(team), "City").await;
        let budget = make_named(&peer, on(coast), "Budget").await;
        make_named(&peer, BlockParent::Root, "Budget of my own").await;
        peer.share(team, harness.account, Access::View, &public)
            .await
            .expect("the sharer shares the folder");
        (team, coast, city, budget)
    });
    finds("budget", &["Team/Coast/Budget"]);
    finds("bud coast", &["Team/Coast/Budget"]);

    let rename = |block, name: &'static str| {
        runtime
            .block_on(peer.define(block, |metadata| {
                metadata.insert(&be_block_content::NAME, &name.to_owned())
            }))
            .expect("the sharer renames the block");
    };
    rename(coast, "Seaside");
    finds("budget", &["Team/Seaside/Budget"]);
    finds("coast", &[]);
    rename(budget, "Costs");
    finds("costs sea", &["Team/Seaside/Costs"]);
    let put = |block, parent| {
        runtime
            .block_on(peer.set_parent(block, parent))
            .expect("the sharer moves the block");
    };
    put(coast, on(city));
    finds("costs", &["Team/City/Seaside/Costs"]);
    put(coast, BlockParent::Detached);
    finds("costs", &[]);
    finds("city", &["Team/City"]);

    runtime
        .block_on(peer.grant(team, harness.account, Access::None))
        .expect("the sharer takes the access back");
    finds("city", &[]);
    wait_until("let go of every name in the folder", |shared| {
        let peer = shared.peer.as_ref().expect("the stack is connected");
        [team, coast, city, budget]
            .iter()
            .all(|block| peer.known_summary(*block).is_none())
    });
    runtime
        .block_on(peer.share(team, harness.account, Access::View, &public))
        .expect("the sharer shares the folder again");
    finds("city", &["Team/City"]);
}
