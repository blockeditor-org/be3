use super::*;
use be_sdk_beui::BlockLocation;

/// The menu it was asked from is another app's sheet, which goes as this one shows: this one
/// begins as high and goes over to its own height.
#[test]
fn on_a_phone_the_pickers_menu_goes_on_from_the_sheet_it_was_asked_in() {
    let (mut workspace, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    workspace.test.catalog(catalog());
    let picking =
        |stands: u32| picking_with(&workspace, filter(), BlockLocation::Root, Some(stands));
    let height = |fixture: &Fixture<PickerRoot>| {
        fixture.test.size().y - fixture.test.rect_of("sheet.handle").top()
    };
    let rises = height(&picking(0));
    let mut fixture = picking(200);
    let goes_on = height(&fixture);
    fixture.test.settle();
    let rests = height(&fixture);
    assert!(
        rises < goes_on,
        "asked in no sheet it rises from the foot, to {rises} while the other gets to {goes_on}"
    );
    assert!(
        (200.0..rests).contains(&goes_on),
        "asked in one it goes on from its height to its own: {goes_on} to {rests}"
    );
}
