use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

/// To go to a file: first what was shown lately, then the folder of the document shown and every
/// folder there is, and only then what may be made there. Enter goes to the first.
#[test]
fn the_picker_goes_to_what_was_shown_lately_or_through_the_folders() {
    for (size, sheet, painting) in [
        (Vec2::new(520.0, 560.0), None, "the_picker_goes_to_a_file"),
        (
            Vec2::new(390.0, 844.0),
            Some(0),
            "the_picker_goes_to_a_file_on_a_phone",
        ),
        (
            Vec2::new(844.0, 390.0),
            Some(0),
            "the_picker_goes_to_a_file_on_a_phone_on_its_side",
        ),
    ] {
        let (mut fixture, _) = editor_sized(Some(size));
        fixture.test.catalog(catalog());
        let places = places(&mut fixture);
        let mut going = filter();
        going.recent = Some(vec![places.budget, places.minutes]);
        going.place = Some(BlockParent::Block(places.work));
        let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, sheet);
        fixture.test.settle();
        fixture.test.snapshot(painting);

        fixture.test.click(format!("picker.folder.{}", places.q4));
        fixture.test.settle();
        assert!(
            !fixture.test.shown("picker.recent") && fixture.says("New in Q4"),
            "a folder gone into shows alone"
        );
        fixture.test.back();
        fixture.test.settle();
        assert!(
            fixture
                .test
                .shown(&format!("picker.folder.{}", places.minutes)),
            "back comes out of it"
        );
        fixture.test.click("picker.out");
        fixture.test.settle();
        fixture.test.click("picker.out");
        fixture.test.settle();
        assert!(
            fixture
                .test
                .shown(&format!("picker.folders.{}", places.space)),
            "and out of the last are all the folders"
        );
        if sheet.is_none() {
            fixture.test.type_text("zq");
            fixture.settle();
            assert!(fixture.says("zq"), "with a mouse the field keeps its keys");
            for _ in 0..2 {
                fixture.test.key(Key::Backspace, Modifiers::NONE);
            }
            fixture.test.settle();
        }
        for shows in [
            format!("picker.folder.{}", places.work),
            format!("picker.folder.{}", places.minutes),
        ] {
            fixture.test.back();
            fixture.test.settle();
            assert!(fixture.test.shown(&shows), "back leads the way it came");
        }
        fixture.test.back();
        fixture.test.settle();
        assert_eq!(
            fixture.test.take_picked(),
            vec![Ok(None)],
            "from where it opened back closes it"
        );
    }
}
