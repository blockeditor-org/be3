use be_sdk_beui::beui::{BackGesture, Input, Key, Modifiers};
use be_sdk_beui::{BlockParent, CreationProgress};

use super::*;

/// The field keeps the keyboard from page to page, though the row it is at goes with the folder. In
/// the card the folder is as opaque as the card is.
#[test]
fn a_folder_left_in_the_picker_chooses_nothing_as_it_slides_away() {
    for sheet in [None, Some(0)] {
        let (mut fixture, _) = editor();
        fixture.test.catalog(catalog());
        let places = places(&mut fixture);
        let mut going = filter();
        going.recent = Some(vec![places.minutes]);
        going.place = Some(BlockParent::Block(places.work));
        let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, sheet);
        fixture.test.settle();
        fixture.test.click(format!("picker.folder.{}", places.q4));
        fixture.test.settle();
        assert!(fixture.says("New in Q4"));
        fixture.test.key(Key::ArrowRight, Modifiers::NONE);

        fixture.test.step(vec![Input::Back(BackGesture::Invoked)]);
        fixture.test.step(Vec::new());
        if sheet.is_none() {
            fixture
                .test
                .snapshot("a_folder_left_in_the_pickers_card_slides_over_the_one_before");
        }
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.test.settle();
        assert!(fixture.test.take_picked().is_empty());
        assert!(fixture.says("New in Work") && !fixture.says("New in Q4"));

        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.test.settle();
        report_creation(&mut fixture, CreationProgress::Created(Uuid::new_v4()));
        let picked = fixture.test.take_picked();
        assert_eq!(picked.len(), 1, "at rest it makes the note");
    }
}
