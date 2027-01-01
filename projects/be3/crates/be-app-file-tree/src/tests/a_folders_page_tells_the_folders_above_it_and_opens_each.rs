use be_sdk_beui::PagePlace;
use be_sdk_beui::be_block::FILES_EDITOR;

use super::*;

#[test]
fn a_folders_page_tells_the_folders_above_it_and_opens_each() {
    let mut fixture = shown_at(Vec2::new(1360.0, 700.0));
    fixture.test.take_opens();
    fixture.test.click(format!("file-tree.path.{MY_FILES}"));
    fixture.settle();
    let opens = fixture.test.take_opens().into_iter();
    let opens: Vec<_> = opens
        .map(|open| (open.block_id, open.editor, open.page))
        .collect();
    assert_eq!(
        opens,
        [(MY_FILES, Some(FILES_EDITOR), Some(PagePlace::Over))]
    );
}
