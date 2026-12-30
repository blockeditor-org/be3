use be_sdk_beui::{HistoryRequest, PagePlace, ShellRequest, ShowRequest};

use super::*;

const PAGE_EDITOR: Uuid = Uuid::from_u128(0x3a_0201);

/// Its block's document is not open, and does not open for it.
#[test]
fn the_history_asked_for_in_a_page_opens_beside_it() {
    let (mut fixture, opened) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), None);
    let info = be_sdk_beui::BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    fixture.test.store().add_block(info);
    show_page(&mut fixture, opened, PAGE_EDITOR, PagePlace::Tab, None);
    let page = child_of(&fixture, opened);
    fixture
        .host
        .request(ShellRequest::Show(ShowRequest::History(HistoryRequest {
            block_id: opened,
            commit: None,
            from: Some(page),
        })));
    fixture.settle();
    fixture.test.settle();
    assert!(fixture.says("Revision history"));
    let children = fixture.test.children();
    let editors: Vec<_> = children
        .iter()
        .filter_map(|placed| match placed.content {
            ChildContent::Block {
                block_id, editor, ..
            } if block_id == opened => Some(editor),
            _ => None,
        })
        .collect();
    assert_eq!(
        editors,
        [Some(PAGE_EDITOR)],
        "the page alone shows the block"
    );
}
