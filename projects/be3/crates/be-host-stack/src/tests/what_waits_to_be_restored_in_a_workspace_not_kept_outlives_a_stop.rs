use be_block::{
    LostAccess, OfflineChoice, OfflineSettings, OfflineSettingsContent, Resolution,
    ResolutionLayers,
};
use be_block_content::BlockMetadata;
use be_block_graph::{Access, BlockParent};
use be_type_text::TextContent;
use be_type_workspace::FolderContent;

use super::*;

/// A note made offline in a folder and set aside waits to be restored since access came back. As
/// the stack stops it lets go of what it holds of the workspace, not kept offline, but the note is not taken
/// for lost, which a company may delete at once.
#[test]
fn what_waits_to_be_restored_in_a_workspace_not_kept_outlives_a_stop() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, false);
    let inside = BlockParent::Block(shared.block);
    let folder = shared.peer.create::<FolderContent>(inside);
    let folder = shared.runtime.block_on(folder).unwrap();
    let note = Uuid::new_v4();
    let peer = with_shared(|held| held.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    let hears = |access| {
        let read = shared.runtime.block_on(peer.summary(folder));
        assert_eq!(read.unwrap().access, access);
    };
    hears(Access::Edit);
    shared.runtime.block_on(peer.refresh_keys(None)).unwrap();
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let plans = BlockMetadata::named("Plans");
    let kept = peer.keep_creation(
        note,
        TextContent::CONTENT_TYPE,
        BlockParent::Block(folder),
        &plans,
        false,
    );
    shared.runtime.block_on(kept).unwrap();
    shared.grant(Access::View);
    // The note is sent once this device heard what became of the folder.
    crate::hold_drains(true);
    harness.relay().offline(false);
    retry_now();
    wait_until("is back", |held| held.connected);
    hears(Access::View);
    let drained = shared.runtime.block_on(peer.drain(|_| false)).unwrap();
    assert_eq!(drained, [be_block_client::Drained::Unsent { block: note }]);
    assert!(peer.unsent()[0].lost());
    shared.grant(Access::Edit);
    hears(Access::Edit);
    assert!(peer.unsent()[0].may_be_sent());

    let mut own = OfflineSettingsContent::default();
    own.apply(&OfflineSettings::keep_workspace(shared.block, Some(false)));
    let resolution = Resolution::resolve(ResolutionLayers {
        this_device: Some(own.root()),
        ..ResolutionLayers::default()
    });
    offline_choice::publish(&resolution, vec![shared.block], false);
    stop_and_wait();
    offline_choice::forget();
    let unsent = peer.unsent();
    assert_eq!(
        unsent.iter().map(|unsent| unsent.block).collect::<Vec<_>>(),
        [note]
    );
    let deleting = OfflineChoice {
        keep: false,
        fixed: false,
        on_lost_access: LostAccess::Delete,
        grace: std::time::Duration::ZERO,
    };
    let expired = super::super::worker::expired_unsent(&unsent, true, &deleting, i64::MAX);
    assert!(expired.is_empty(), "{unsent:?}");
}
