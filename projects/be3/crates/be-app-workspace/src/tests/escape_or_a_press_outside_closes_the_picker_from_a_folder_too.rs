use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{Key, Modifiers, pos2};

use super::*;

/// Back is what goes out of the folder.
#[test]
fn escape_or_a_press_outside_closes_the_picker_from_a_folder_too() {
    let closed = |sheet, outside: bool| {
        let (mut fixture, _) = editor();
        fixture.test.catalog(catalog());
        let places = places(&mut fixture);
        let mut going = filter();
        going.place = Some(BlockParent::Block(places.work));
        let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, sheet);
        fixture.test.settle();
        fixture.test.click(format!("picker.folder.{}", places.q4));
        fixture.test.settle();
        assert!(fixture.says("New in Q4"));
        match outside {
            true => fixture.test.click(pos2(5.0, 5.0)),
            false => fixture.test.key(Key::Escape, Modifiers::NONE),
        }
        fixture.test.settle();
        fixture.test.take_picked()
    };
    for (sheet, outside) in [(None, false), (Some(0), false), (Some(0), true)] {
        assert_eq!(closed(sheet, outside), [Ok(None)], "{sheet:?} {outside}");
    }
}
