use be_sdk_beui::BlockParent;

use super::*;

#[test]
fn on_a_wide_phone_the_picker_fills_the_screens_width() {
    let width = 600.0;
    let (mut fixture, _) = editor_sized(Some(Vec2::new(width, 900.0)));
    fixture.test.catalog(catalog());
    let mut fixture = picking_with(&fixture, filter(), BlockParent::Root, Some(0));
    fixture.test.settle();
    let search = fixture.test.rect_of("picker.search");
    let close = fixture.test.rect_of("picker.close");
    assert!(
        search.left() < 40.0 && close.right() > width - 40.0,
        "the picker is a sheet whose content fills the screen's width rather than keeping the card's: {search:?}"
    );
    fixture
        .test
        .snapshot("on_a_wide_phone_the_picker_fills_the_screens_width");
}
