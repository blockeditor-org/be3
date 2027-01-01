use be_sdk_api::shell_types::DragEnd;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{Lifted, PagePlace};
use be_type_workspace::FolderContent;

use super::*;

/// It says as it is lifted, before it leaves the files, which tab it is: a folder a page of the files,
/// and any other its document; and that it is let go of, unless that is opened.
#[test]
fn a_row_dragged_out_says_which_tab_it_is() {
    let folder = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let inner = named_block(4, FolderContent::CONTENT_TYPE, folder.id, "House");
    let notes = named_block(5, PLAIN, folder.id, "Notes");
    let mut fixture = page(folder.clone(), vec![inner.clone(), notes.clone()]);
    fixture.test.take_opens();
    let away = Pos2::new(-20.0, 0.0);
    for (block, page, end) in [
        (&inner, Some(PagePlace::Tab), DragEnd::Opened),
        (&notes, None, DragEnd::Taken),
        (&notes, None, DragEnd::PutDown),
    ] {
        let from = fixture.row(block.id).center();
        fixture.test.down(from, PointerButton::Primary);
        fixture.test.hover(from + Vec2::new(0.0, 4.0));
        fixture.test.hover(from + Vec2::new(0.0, 10.0));
        fixture.settle();
        assert_eq!(fixture.test.take_drags(), [], "it is in the files still");
        let opens = fixture.test.take_opens();
        let [open] = &opens[..] else {
            panic!("it says so once: {opens:?}");
        };
        assert_eq!((open.block_id, open.page), (block.id, page));
        assert_eq!(open.via, Some(folder.id));
        let Some(Lifted::As(number)) = open.lifted else {
            panic!("it is lifted: {open:?}");
        };
        fixture.test.hover(away);
        fixture.settle();
        let started = fixture.test.take_drags();
        let [Some(start)] = &started[..] else {
            panic!("it is dragged out once: {started:?}");
        };
        assert_eq!(start.opens, Some(number));
        assert_eq!(fixture.test.take_opens(), []);
        fixture.test.drag_ended(end);
        fixture.settle();
        let said = fixture.test.take_opens();
        let said: Vec<_> = said.into_iter().map(|open| open.lifted).collect();
        match end {
            DragEnd::Opened => assert_eq!(said, [], "the shell opens it, and knows"),
            _ => assert_eq!(said, [Some(Lifted::LetGo(number))]),
        }
        fixture.test.up(away, PointerButton::Primary);
        fixture.settle();
    }
    assert_eq!(fixture.asked(), [], "nothing moves");
}
