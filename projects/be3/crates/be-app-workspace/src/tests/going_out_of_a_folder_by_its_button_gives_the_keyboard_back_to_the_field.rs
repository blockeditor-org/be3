use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

/// The button goes with the last folder, and typing goes on in the field.
#[test]
fn going_out_of_a_folder_by_its_button_gives_the_keyboard_back_to_the_field() {
    for sheet in [None, Some(0)] {
        let (mut fixture, _) = editor();
        fixture.test.catalog(catalog());
        let places = places(&mut fixture);
        let mut going = filter();
        going.recent = Some(Vec::new());
        going.place = Some(BlockParent::Block(places.space));
        let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, sheet);
        fixture.test.settle();
        fixture.test.key(Key::Tab, Modifiers::NONE);
        fixture.settle();
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.settle();
        fixture.test.settle();
        assert!(!fixture.test.shown("picker.out"), "out of the last folder");
        fixture.test.type_text("zq");
        fixture.settle();
        assert!(fixture.says("zq"), "the field has the keys");
    }
}
