use be_sdk_beui::Focus;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::shell::Shell;
use be_type_workspace::FolderContent;

use super::*;

/// A folder has no editor, so opening one from quick open or a card makes the shell report it as
/// the focus: the files show its row, selected, and open it to show what it holds.
#[test]
fn a_folder_opened_from_elsewhere_is_revealed_open_and_selected() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let inner_folder = Uuid::from_u128(6);
    let report = named_block(7, PLAIN, inner_folder, "Report");
    let mut inner = named_block(6, FolderContent::CONTENT_TYPE, Uuid::from_u128(4), "Drafts");
    inner.references = vec![report.id];
    let listed = folder_of(&mut fixture, 4, "Projects", vec![inner.clone()]);
    my_files(&mut fixture, vec![listed.clone()]);
    fixture.settle();
    assert!(!fixture.test.shown(&format!("file-tree.{}.row", report.id)));

    Shell::of(fixture.test.editor()).report_focus(Focus {
        block_id: Some(inner_folder),
        block_type: FolderContent::CONTENT_TYPE,
        editor: None,
        via: vec![listed.id, MY_FILES],
    });
    fixture.settle();
    // What each folder holds is listed once the files ask, as they open it.
    for (folder, inside) in [
        (listed.id, vec![inner.clone()]),
        (inner_folder, vec![report.clone()]),
    ] {
        fixture
            .host
            .set_blocks(be_sdk_beui::BlockQuery::References(folder), inside);
        fixture.settle();
    }

    assert!(
        fixture.test.shown(&format!("file-tree.{inner_folder}.row")),
        "the folders above it open to show it"
    );
    assert!(
        fixture.test.shown(&format!("file-tree.{}.row", report.id)),
        "it opens to show what it holds"
    );
    fixture
        .test
        .snapshot("a_folder_opened_from_elsewhere_is_revealed_open_and_selected");
}
