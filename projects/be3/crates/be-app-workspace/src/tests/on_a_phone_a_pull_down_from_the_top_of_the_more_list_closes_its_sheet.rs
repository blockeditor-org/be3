use std::time::Duration;

use be_sdk_beui::BlockLocation;
use be_sdk_beui::beui::{TouchPhase, pos2};

use super::*;

#[test]
fn on_a_phone_a_pull_down_from_the_top_of_the_more_list_closes_its_sheet() {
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
    let list = pos2(200.0, 300.0);
    let swipe = |fixture: &mut Fixture<PickerRoot>, by: f32| {
        fixture.test.fingers(TouchPhase::Start, &[(1, list)]);
        for step in 1..=10 {
            let along = list + Vec2::new(0.0, by * step as f32 / 10.0);
            fixture.test.advance(Duration::from_millis(16));
            fixture.test.fingers(TouchPhase::Move, &[(1, along)]);
        }
        let end = list + Vec2::new(0.0, by);
        fixture.test.fingers(TouchPhase::End, &[(1, end)]);
        fixture.test.settle();
    };
    let first = fixture.test.rect_of("picker.search");
    swipe(&mut fixture, -100.0);
    assert_eq!(
        fixture.test.rect_of("picker.search"),
        first,
        "the search stays where it is while the list scrolls under it"
    );
    swipe(&mut fixture, 90.0);
    assert!(
        fixture.test.shown("picker.search"),
        "a pull that only scrolls the list back leaves the sheet"
    );
    swipe(&mut fixture, -100.0);
    swipe(&mut fixture, 220.0);
    assert!(
        !fixture.test.shown("picker.search"),
        "and one that goes on past its top closes it, in the same drag"
    );
}
