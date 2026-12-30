use be_sdk_beui::PagePlace;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

/// A folder opens as a page of the files in a tab of its own, and any other as its document. Of
/// several, none does.
#[test]
fn a_row_dropped_where_the_dock_takes_it_opens_there() {
    let folder = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let inner = named_block(4, FolderContent::CONTENT_TYPE, folder.id, "House");
    let notes = named_block(5, PLAIN, folder.id, "Notes");
    let mut fixture = page(folder.clone(), vec![inner.clone(), notes.clone()]);
    fixture.test.take_opens();
    for (block, page) in [(&inner, Some(PagePlace::Tab)), (&notes, None)] {
        fixture.lift(block.id);
        let started = fixture.test.take_drags();
        assert!(matches!(&started[..], [Some(start)] if start.opens));
        fixture.test.drag_opens(7);
        fixture.settle();
        let opens = fixture.test.take_opens();
        let [open] = &opens[..] else {
            panic!("it opens once: {opens:?}");
        };
        assert_eq!(
            (open.block_id, open.page, open.place, open.keyboard),
            (block.id, page, Some(7), true)
        );
        assert_eq!(open.via, Some(folder.id));
        let at = Pos2::new(-20.0, 0.0);
        fixture.test.up(at, PointerButton::Primary);
        fixture.settle();
    }
    assert_eq!(fixture.asked(), [], "nothing moves");
}
