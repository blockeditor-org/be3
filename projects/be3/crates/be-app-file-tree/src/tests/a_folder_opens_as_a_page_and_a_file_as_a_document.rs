use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Key;
use be_sdk_beui::{OpenRequest, PagePlace};
use be_type_workspace::FolderContent;

use super::*;

/// A folder opens over the page it is listed in, and with the middle button, Ctrl+Enter or from its
/// menu in a tab of its own.
#[test]
fn a_folder_opens_as_a_page_and_a_file_as_a_document() {
    let projects = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let notes = named_block(3, PLAIN, MY_FILES, "Notes");
    let inside = vec![projects.clone(), notes.clone()];
    let mut fixture = phone_page(my_files_info(&inside), inside);

    let folder = projects.id;
    let row = format!("file-tree.{folder}.row");
    let page = |place, keyboard| OpenRequest {
        via: Some(MY_FILES),
        editor: Some(FILES_EDITOR),
        page: Some(place),
        keyboard,
        ..OpenRequest::of(folder, FolderContent::CONTENT_TYPE)
    };
    fixture.test.click(row.clone());
    fixture.settle();
    assert_eq!(fixture.test.take_opens(), [page(PagePlace::Over, false)]);
    press(&mut fixture, Key::Enter, Modifiers::NONE);
    assert_eq!(fixture.test.take_opens(), [page(PagePlace::Over, false)]);
    press(&mut fixture, Key::Enter, Modifiers::CTRL);
    assert_eq!(fixture.test.take_opens(), [page(PagePlace::Tab, true)]);
    let at = fixture.test.rect_of(&row).center();
    fixture.test.down(at, PointerButton::Middle);
    fixture.test.up(at, PointerButton::Middle);
    fixture.settle();
    assert_eq!(fixture.test.take_opens(), [page(PagePlace::Tab, false)]);

    fixture.test.click(format!("file-tree.{}.row", notes.id));
    fixture.settle();
    let opens = fixture.test.take_opens();
    let opens: Vec<_> = opens
        .iter()
        .map(|open| (open.block_id, open.page))
        .collect();
    assert_eq!(opens, [(notes.id, None)], "a file is a document");
}
