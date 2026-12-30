use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Key;
use be_sdk_beui::{BlockQuery, OpenRequest, PagePlace};
use be_type_workspace::FolderContent;

use super::*;

/// A folder opens over the page it is listed in, and with the middle button, Ctrl+Enter or from its
/// menu in a tab of its own; its chevron opens it where it is.
#[test]
fn a_folder_opens_as_a_page_and_a_file_as_a_document() {
    let mut fixture = phone();
    containers_hold_blocks(&mut fixture);
    let roadmap = named_block(4, PLAIN, Uuid::from_u128(2), "Roadmap");
    let projects = folder_of(&mut fixture, 2, "Projects", vec![roadmap.clone()]);
    let notes = named_block(3, PLAIN, MY_FILES, "Notes");
    my_files(&mut fixture, vec![projects.clone(), notes.clone()]);
    fixture.settle();
    fixture
        .test
        .snapshot("a_phone_lists_the_top_level_of_the_files");

    let folder = projects.id;
    fixture.test.click(format!("file-tree.{folder}.chevron"));
    fixture.settle();
    fixture
        .host
        .set_blocks(BlockQuery::References(folder), vec![roadmap.clone()]);
    fixture.settle();
    assert!(fixture.test.shown(&format!("file-tree.{}.row", roadmap.id)));
    assert!(fixture.opened().is_empty(), "it opens where it is");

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

    fixture.test.click(format!("file-tree.{}.row", roadmap.id));
    fixture.settle();
    let opens = fixture.test.take_opens();
    let opens: Vec<_> = opens
        .iter()
        .map(|open| (open.block_id, open.page))
        .collect();
    assert_eq!(opens, [(roadmap.id, None)], "a file is a document");
}
