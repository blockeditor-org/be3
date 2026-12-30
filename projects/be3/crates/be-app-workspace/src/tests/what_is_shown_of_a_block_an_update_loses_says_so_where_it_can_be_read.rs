use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::{
    AccessLevel, BlockInfo, OpenRequest, PagePlace, ShellRequest, ShowBlock, ShowRequest,
    Unreadable,
};

use super::*;

/// A checkout, which no template makes, and a game joined but not viewed say so; a list of what is
/// in a document and one that is gone do not.
#[test]
fn what_is_shown_of_a_block_an_update_loses_says_so_where_it_can_be_read() {
    const CHECKOUT: Uuid = Uuid::from_u128(0x7e_3000);
    type Change = fn(&mut BlockInfo, &mut OpenRequest);
    let cases: [(&str, Uuid, bool, Change); 4] = [
        ("a checkout", CHECKOUT, true, |_, _| {}),
        ("joined", TEMPLATE_TYPE, true, |info, _| {
            info.access = AccessLevel::Join;
        }),
        ("its files", TEMPLATE_TYPE, false, |_, open| {
            open.editor = Some(FILES_EDITOR);
            open.page = Some(PagePlace::Tab);
        }),
        ("gone", TEMPLATE_TYPE, false, |info, _| {
            info.unreadable = Some(Unreadable::Gone);
        }),
    ];
    for (named, block_type, says, change) in cases {
        let (mut fixture, _) = editor_sized(Some(WIDE));
        let mut catalog = early_catalog();
        let mut checkout = catalog.types[0].clone();
        checkout.block_type = CHECKOUT;
        checkout.display_name = "Checkout".to_owned();
        checkout.press = be_sdk_api::Press::Open;
        checkout.early = true;
        catalog.types.push(checkout);
        fixture.test.catalog(catalog);
        let block = Uuid::new_v4();
        let mut info = BlockInfo::new(block, block_type, BlockParent::Root);
        info.set_name("Plan");
        let mut open = OpenRequest::of(block, block_type);
        change(&mut info, &mut open);
        fixture.test.store().add_block(info);
        let shown = ShowRequest::Block(ShowBlock { open, from: None });
        fixture.host.request(ShellRequest::Show(shown));
        fixture.settle();
        fixture.test.settle();
        assert!(fixture.says("Plan"), "{named} is shown");
        assert_eq!(fixture.says("will be lost"), says, "{named}");
    }
}
