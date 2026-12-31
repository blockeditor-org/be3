use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{BackGesture, Input, Key, Modifiers};

use super::*;

/// In the card the page is as opaque as the card is. Escape and a press outside close the picker
/// from it, and back alone goes to the page before.
#[test]
fn a_page_left_in_the_picker_chooses_nothing_as_it_slides_away() {
    for sheet in [None, Some(0)] {
        let (mut beside, _) = editor();
        beside.test.catalog(catalog());
        let places = places(&mut beside);
        let making = || {
            let into = making_in(BlockParent::Block(places.work));
            let mut fixture = picking_with(&beside, into, BlockParent::Unfiled, sheet);
            fixture.test.settle();
            more_kinds(&mut fixture);
            assert!(fixture.test.shown("picker.search") && !fixture.test.shown("picker.name"));
            fixture
        };
        let mut fixture = making();
        fixture.test.click("picker.search");
        fixture.test.type_text("no");
        fixture.settle();

        fixture.test.step(vec![Input::Back(BackGesture::Invoked)]);
        fixture.test.step(Vec::new());
        if sheet.is_none() {
            fixture
                .test
                .snapshot("a_page_left_in_the_pickers_card_slides_over_the_one_before");
        }
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.test.settle();
        assert!(fixture.test.take_picked().is_empty() && fixture.test.children().is_empty());
        assert!(fixture.test.shown("picker.name"));

        let mut fixture = making();
        fixture.test.key(Key::Escape, Modifiers::NONE);
        fixture.test.settle();
        assert_eq!(fixture.test.take_picked(), [Ok(None)]);
    }
}
