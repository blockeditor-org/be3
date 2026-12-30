use super::*;

const PAGE_EDITOR: Uuid = Uuid::from_u128(0x3a_0201);

#[test]
fn a_document_closed_while_a_page_of_it_stays_is_the_focus_no_more() {
    let (mut fixture, opened) = profiled(None);
    let info = be_sdk_beui::BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    fixture.test.store().add_block(info);
    show(&mut fixture, opened, None);
    let place = be_sdk_beui::PagePlace::Tab;
    show_page(&mut fixture, opened, PAGE_EDITOR, place, None);
    assert_eq!(fixture.focused(), Some(opened));
    close_tab(&mut fixture, "2");
    assert_eq!(fixture.tab_closes().len(), 1, "its page is still there");
    assert_eq!(fixture.focused(), None);
}
