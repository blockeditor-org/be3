use be_sdk_beui::PagePlace;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

/// It says as it leaves the files which tab it is: a folder a page of the files, and any other its
/// document. Of several, none is.
#[test]
fn a_row_dragged_out_says_which_tab_it_is() {
    let folder = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let inner = named_block(4, FolderContent::CONTENT_TYPE, folder.id, "House");
    let notes = named_block(5, PLAIN, folder.id, "Notes");
    let mut fixture = page(folder.clone(), vec![inner.clone(), notes.clone()]);
    fixture.test.take_opens();
    for (block, page) in [(&inner, Some(PagePlace::Tab)), (&notes, None)] {
        fixture.lift(block.id);
        let started = fixture.test.take_drags();
        let [Some(start)] = &started[..] else {
            panic!("it is dragged out once: {started:?}");
        };
        let opens = fixture.test.take_opens();
        let [open] = &opens[..] else {
            panic!("it opens once: {opens:?}");
        };
        assert_eq!(
            (open.block_id, open.page, open.lifted),
            (block.id, page, start.opens)
        );
        assert!(open.lifted.is_some());
        assert_eq!(open.via, Some(folder.id));
        fixture.test.drag_ended(true);
        fixture.settle();
        assert!(fixture.test.take_opens().is_empty(), "the shell opens it");
        let at = Pos2::new(-20.0, 0.0);
        fixture.test.up(at, PointerButton::Primary);
        fixture.settle();
    }
    assert_eq!(fixture.asked(), [], "nothing moves");
}
