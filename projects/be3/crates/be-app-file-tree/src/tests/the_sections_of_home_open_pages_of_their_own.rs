use be_sdk_beui::be_block::{FILES_EDITOR, FilesPage, UNFILED_TYPE, unfiled};
use be_sdk_beui::be_block_content::VIEW_TYPE;
use be_sdk_beui::{BlockQuery, PagePlace};

use super::*;

#[test]
fn the_sections_of_home_open_pages_of_their_own() {
    let (organization, account) = (Uuid::nil(), Uuid::nil());
    let sections = [
        ("unfiled", unfiled(organization, account), UNFILED_TYPE),
        ("shared", SHARED, VIEW_TYPE),
        (
            "deleted",
            FilesPage::Deleted.block(organization, account),
            VIEW_TYPE,
        ),
    ];
    for mut home in [editor(), phone()] {
        my_files(&mut home, Vec::new());
        home.settle();
        for (named, block, block_type) in sections {
            home.test.click(format!("file-tree.{named}.row"));
            home.settle();
            let opens = home.test.take_opens();
            let [open] = &opens[..] else {
                panic!("{named} opens one page, not {opens:?}")
            };
            assert_eq!((open.block_id, open.block_type), (block, block_type));
            assert_eq!(open.editor, Some(FILES_EDITOR));
            assert_eq!(open.page, Some(PagePlace::Over));
        }
    }

    let (_, block, block_type) = sections[0];
    let mut page = section_page(block, block_type, false);
    let mut note = named_block(5, PLAIN, MY_FILES, "Note");
    note.parent = Some(BlockParent::Unfiled);
    page.host.set_blocks(BlockQuery::Unfiled, vec![note.clone()]);
    page.host.set_blocks(BlockQuery::Backrefs(note.id), Vec::new());
    page.settle();
    assert!(!page.test.shown("file-tree.unfiled.row"));
    assert!(page.test.shown(&format!("file-tree.{}.row", note.id)));
    page.test.pick_menu("file-tree.unfiled.move-unused");
    page.settle();
    assert!(matches!(
        page.asked()[..],
        [(id, BlockCommand::Delete { source: BlockParent::Unfiled, .. })] if id == note.id
    ));
}
