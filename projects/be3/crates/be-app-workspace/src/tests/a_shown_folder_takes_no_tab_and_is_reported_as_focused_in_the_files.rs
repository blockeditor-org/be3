use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

/// A folder has no editor (projects/be3/guides/blocks/workspaces.md): shown from quick open or a card, it
/// opens no tab, and is reported as the focus, which the files reveal, until a block's tab is
/// shown again.
#[test]
fn a_shown_folder_takes_no_tab_and_is_reported_as_focused_in_the_files() {
    let (mut fixture, opened) = editor();
    fixture.test.catalog(catalog());
    fixture.settle();
    show(&mut fixture, opened, None);
    let (folder, holder) = (Uuid::new_v4(), Uuid::new_v4());

    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: folder,
                block_type: FolderContent::CONTENT_TYPE,
                via: Some(holder),
                editor: None,
                at: None,
                keyboard: false,
            },
            from: None,
        }),
    ));
    fixture.settle();

    assert_eq!(fixture.shown(), vec![opened], "the folder takes no tab");
    assert_eq!(
        fixture.focused(),
        Some(folder),
        "it is the focus the files show"
    );
    assert_eq!(fixture.test.editor().focused().current().via, vec![holder]);

    let second = Uuid::new_v4();
    show(&mut fixture, second, None);
    assert_eq!(
        fixture.focused(),
        Some(second),
        "a block's tab shown takes the focus back"
    );
}
