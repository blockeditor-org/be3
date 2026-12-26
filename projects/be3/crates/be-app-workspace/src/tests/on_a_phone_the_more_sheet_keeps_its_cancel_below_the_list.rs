use be_sdk_beui::BlockLocation;

use super::*;

#[test]
fn on_a_phone_the_more_sheet_keeps_its_cancel_below_the_list() {
    let size = Vec2::new(390.0, 560.0);
    let (mut fixture, _) = editor_sized(Some(size));
    let mut types = catalog();
    let note = types.templates[0].clone();
    types
        .templates
        .extend((0..30).map(|index| be_sdk_beui::TemplateDescriptor {
            template: format!("note-{index}"),
            name: format!("Note {index}"),
            category: be_sdk_beui::TemplateCategory::Regular,
            ..note.clone()
        }));
    fixture.test.catalog(types);
    let mut fixture = picking_with(&fixture, filter(), BlockLocation::Root, Some(0));
    fixture.test.click("picker.more");
    fixture.test.settle();
    let cancel = fixture.test.rect_of("picker.cancel");
    assert!(
        cancel.bottom() <= size.y && cancel.top() > size.y / 2.0,
        "Cancel stays in view at the foot of the sheet, below the list that scrolls: {cancel:?}"
    );
    fixture.test.leave();
    fixture
        .test
        .snapshot("on_a_phone_the_more_sheet_keeps_its_cancel_below_the_list");
}
