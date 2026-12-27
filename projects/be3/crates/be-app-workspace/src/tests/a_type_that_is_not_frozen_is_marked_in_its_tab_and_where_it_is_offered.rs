use super::*;

#[test]
fn a_type_that_is_not_frozen_is_marked_in_its_tab_and_where_it_is_offered() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(early_catalog());
    let block = Uuid::new_v4();
    let mut info = be_sdk_beui::BlockInfo::new(block, TEMPLATE_TYPE, BlockParent::Root);
    info.set_name("Plan");
    fixture.test.store().add_block(info);
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: block,
                block_type: TEMPLATE_TYPE,
                via: None,
                editor: None,
                at: None,
                keyboard: false,
            },
            from: None,
        }),
    ));
    fixture.settle();
    assert_eq!(described(&fixture), 1, "its tab says so");
    fixture.test.snapshot("a_type_not_frozen_in_its_tab");

    let mut picker = picking(&fixture, filter(), BlockParent::Root);
    picker.test.settle();
    assert_eq!(described(&picker), 1, "only its row in the add menu does");
    picker.test.snapshot("a_type_not_frozen_in_the_add_menu");
    picker.test.click("picker.more");
    picker.test.settle();
    picker.test.snapshot("a_type_not_frozen_in_the_full_list");
}
