use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockQuery, PickedBlock};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

/// New and New workspace are in the command palette while one folder is shown alone, where what
/// they make has no row.
#[test]
fn what_is_made_outside_the_folder_shown_alone_is_shown_among_all_files() {
    // A workspace, a folder to be named, and one named in the picker.
    for (workspace, name) in [(true, None), (false, None), (false, Some("Trips"))] {
        let Listed {
            mut fixture,
            folder,
            ..
        } = listed();
        fixture.choose_more(folder.id, "Show only this in sidebar");
        assert!(fixture.test.shown("file-tree.all-files"));

        let made = match workspace {
            true => {
                fixture.test.run_action("file-tree.new-workspace");
                fixture.settle();
                let store = fixture.test.store();
                let made = store.created().into_iter().find(|id| {
                    store
                        .block(*id)
                        .is_some_and(|info| info.block_type == WorkspaceContent::CONTENT_TYPE)
                });
                made.expect("a workspace is made")
            }
            false => {
                let made = Uuid::from_u128(90);
                fixture.test.run_action("file-tree.new");
                fixture.settle();
                fixture.test.answer_picker(Ok(Some(PickedBlock {
                    block_id: made,
                    block_type: FolderContent::CONTENT_TYPE,
                    linked: false,
                    name: name.map(str::to_owned),
                    placed: None,
                    at: None,
                })));
                let mut info = named_block(
                    90,
                    FolderContent::CONTENT_TYPE,
                    MY_FILES,
                    name.unwrap_or("Untitled"),
                );
                info.parent = Some(BlockParent::Unfiled);
                fixture.host.set_blocks(BlockQuery::Unfiled, vec![info]);
                fixture.settle();
                made
            }
        };

        assert!(!fixture.test.shown("file-tree.all-files"));
        assert!(fixture.test.shown(&format!("file-tree.{made}.row")));
        assert_eq!(
            fixture.test.shown(&format!("file-tree.{made}.rename")),
            name.is_none(),
            "its name is typed in its row, unless it has one"
        );
    }
}
