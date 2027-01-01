use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::beui::Key;
use be_sdk_beui::{OpenRequest, PagePlace};

use super::*;

/// As a folder's does, from its row: two clicks, Enter, the middle button and its menu open it. One
/// click folds it, and what opens it leaves it folded as it was.
#[test]
fn a_section_of_the_files_opens_as_a_page_of_its_own() {
    for (section, row) in [
        (FilesSection::Unfiled, "file-tree.unfiled.row"),
        (FilesSection::Shared, "file-tree.shared.row"),
        (FilesSection::Deleted, "file-tree.deleted.row"),
    ] {
        let mut fixture = editor();
        my_files(&mut fixture, Vec::new());
        fixture.settle();
        let block = section.block(Uuid::nil(), Uuid::nil());
        let page = |place, keyboard| OpenRequest {
            editor: Some(FILES_EDITOR),
            page: Some(place),
            keyboard,
            ..OpenRequest::of(block, section.block_type())
        };
        let over = [page(PagePlace::Over, false)];
        let chevron = row.replace(".row", ".chevron");
        let fold = |fixture: &Fixture| fixture.test.accessible_label(&chevron);
        let before = fold(&fixture);
        fixture.test.click(row);
        fixture.settle();
        assert_eq!(fixture.test.take_opens(), []);
        assert_ne!(fold(&fixture), before);
        fixture.test.click(row);
        fixture.settle();
        assert_eq!(fixture.test.take_opens(), over);
        press(&mut fixture, Key::Enter, Modifiers::NONE);
        assert_eq!(fixture.test.take_opens(), over);
        press(&mut fixture, Key::Enter, Modifiers::CTRL);
        assert_eq!(fixture.test.take_opens(), [page(PagePlace::Tab, true)]);
        assert_eq!(fold(&fixture), before);

        let at = fixture.test.rect_of(row).center();
        for (chosen, place) in [
            ("Open", PagePlace::Over),
            ("Open in new tab", PagePlace::Tab),
        ] {
            fixture.test.down(at, PointerButton::Secondary);
            fixture.test.up(at, PointerButton::Secondary);
            fixture.settle();
            for not in ["Rename", "Share", "Delete", "Settings", "More"] {
                assert!(!fixture.offers(not), "{not} is not done to {section:?}");
            }
            fixture.click_item(chosen);
            assert_eq!(fixture.test.take_opens(), [page(place, false)]);
        }
    }
}
