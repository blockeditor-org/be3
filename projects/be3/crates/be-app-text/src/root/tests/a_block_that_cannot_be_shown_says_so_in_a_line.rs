use be_sdk_beui::AccessLevel;

use super::*;

#[test]
fn a_block_that_cannot_be_shown_says_so_in_a_line() {
    let mut hidden = BlockInfo::new(LINKED, ImageContent::CONTENT_TYPE, BlockParent::Root);
    hidden.parent = None;
    hidden.author = None;
    hidden.access = AccessLevel::KnowExists;
    let (mut editor, _) = linking(hidden);
    editor.run();
    assert!(shown_block(&editor).is_none());
    assert!(shows(&editor, "No access"));

    let gone = Uuid::from_u128(0x0b);
    let url = block_url("https://example.com/", ORGANIZATION_ID, gone);
    peer_insert(&mut editor, 0, &format!("![Gone.png]({url})\n"));
    editor.run();
    assert!(shows(&editor, "Block unavailable"));
    editor.snapshot("a_block_that_cannot_be_shown_says_so_in_a_line");
}
