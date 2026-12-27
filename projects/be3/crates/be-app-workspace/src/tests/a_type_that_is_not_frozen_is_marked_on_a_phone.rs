use super::*;

#[test]
fn a_type_that_is_not_frozen_is_marked_on_a_phone() {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.catalog(early_catalog());
    let mut picker = picking_with(&fixture, filter(), BlockLocation::Root, Some(0));
    picker.test.settle();
    picker
        .test
        .snapshot("a_type_not_frozen_in_the_phone_add_menu");
}
