use super::*;

use be_block_content::BlockMetadata;
use be_block_graph::{Access, BlockParent};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;

/// A folder with notes in it, made offline in a workspace this account may only view since: the
/// person is told once that the folder was not sent, by its name, and finds it among the unsent
/// edits as one row that says how many files were made in it. Discarding the row discards them all.
#[test]
fn a_folder_made_offline_where_access_was_lost_is_told_once_and_discarded_with_its_notes() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, false);
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let folder = Uuid::new_v4();
    create(
        folder,
        FolderContent::CONTENT_TYPE,
        BlockParent::Block(shared.block),
        BlockMetadata::named("Plans"),
        None,
        false,
    );
    for name in ["First", "Second"] {
        create(
            Uuid::new_v4(),
            TextContent::CONTENT_TYPE,
            BlockParent::Block(folder),
            BlockMetadata::named(name),
            Some(TextBlock::of(name).written()),
            false,
        );
    }
    shared.grant(Access::View);
    harness.relay().offline(false);
    retry_now();
    shared.heard(Access::View);

    wait_until("set all of it aside", |held| held.unsent.len() == 3);
    let told = noticed("among the unsent edits");
    assert!(
        told.contains("You may no longer make \u{201c}Plans\u{201d}"),
        "{told}"
    );
    let rows = crate::unsent();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        (rows[0].block, rows[0].name.as_deref(), rows[0].made_in),
        (folder, Some("Plans"), 2)
    );

    shared.grant(Access::Edit);
    wait_until("may be sent again", |held| {
        held.unsent.iter().all(|unsent| unsent.may_be_sent())
    });
    assert_eq!(notices_about("among the unsent edits"), [told]);

    discard_listed(folder);
    wait_until("discarded all of it", |held| held.unsent.is_empty());
}
