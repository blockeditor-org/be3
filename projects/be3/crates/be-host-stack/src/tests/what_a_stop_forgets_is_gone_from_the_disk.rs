use be_block::{OfflineSettings, OfflineSettingsContent, Resolution, ResolutionLayers};
use be_type_workspace::WorkspaceContent;

use super::*;

/// What is in a workspace this device does not keep offline goes as the stack stops, after its last edits:
/// that too is on the disk by then.
#[test]
fn what_a_stop_forgets_is_gone_from_the_disk() {
    let harness = Harness::start();
    harness.connect();
    let (workspace, inside) = (Uuid::new_v4(), Uuid::new_v4());
    let make = |block, parent| {
        let named = be_block_content::BlockMetadata::named("Team");
        create(
            block,
            WorkspaceContent::CONTENT_TYPE,
            parent,
            named,
            None,
            false,
        );
    };
    make(workspace, be_block_graph::BlockParent::Root);
    make(inside, be_block_graph::BlockParent::Block(workspace));
    flush_and_send();
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    wait_until("kept what is in the workspace", |_| {
        peer.known_summary(inside).is_some() && !peer.uncreated(inside)
    });

    let mut settings = OfflineSettingsContent::default();
    settings.apply(&OfflineSettings::keep_workspace(workspace, Some(false)));
    let resolution = Resolution::resolve(ResolutionLayers {
        this_device: Some(settings.root()),
        ..ResolutionLayers::default()
    });
    offline_choice::publish(&resolution, vec![workspace], false);
    assert!(!offline_choice::choice(workspace).keep);
    stop_and_wait();
    assert!(peer.known_summary(inside).is_none(), "forgotten");
    assert!(!peer.any_waits(), "on the disk too");
    offline_choice::forget();
}
