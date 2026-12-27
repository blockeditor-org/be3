use super::*;

use be_block::{OfflinePolicy, OfflineSettings, Resolution, ResolutionLayers};
use be_block_graph::BlockParent;

/// What a workspace that is not kept offline held is forgotten as the stack stops, so the next
/// one asks for all of it, not only for what changed since.
#[test]
fn names_of_a_workspace_not_kept_offline_are_listed_again_after_a_restart() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    let device = Device::online(&harness);
    let peer = std::sync::Arc::clone(&device.peer.borrow());
    device.runtime.block_on(async {
        let named = be_block_content::BlockMetadata::named("Team");
        let (team, workspace) = (Uuid::now_v7(), be_block::WORKSPACE_TYPE);
        peer.create_block(team, workspace, BlockParent::Root, &named, false)
            .await
            .expect("the server takes the workspace");
        make_named(&peer, BlockParent::Block(team), "Budget").await;
    });
    crate::offline_choice::publish(
        &Resolution::resolve(ResolutionLayers {
            organization_policy: Some(OfflineSettings {
                policy: Some(OfflinePolicy::Blocked),
                ..OfflineSettings::default()
            }),
            ..ResolutionLayers::default()
        }),
        Vec::new(),
        true,
    );
    harness.connect();
    finds("budget", &["Team/Budget"]);
    quit();
    harness.connect();
    finds("budget", &["Team/Budget"]);
    crate::offline_choice::forget();
}
