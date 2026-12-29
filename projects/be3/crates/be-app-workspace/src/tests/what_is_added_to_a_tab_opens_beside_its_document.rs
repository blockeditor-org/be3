use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ChildContent, PickedBlock};

use super::*;

/// The picker placed last, as what it was asked says.
fn asked(fixture: &Fixture) -> be_sdk_beui::BlockFilter {
    let placed = fixture.test.placed_picker().expect("the picker is open");
    match placed.content {
        ChildContent::Picker { filter, .. } => filter,
        _ => unreachable!("placed_picker finds only a picker"),
    }
}

/// Add asks where to go, starting from what was shown lately and the document shown, and what is
/// chosen is one more document of the tab. Ctrl+K asks the same, and goes to one open where it is.
#[test]
fn what_is_added_to_a_tab_opens_beside_its_document() {
    let (mut fixture, _) = profiled_sized(Some(Vec2::new(390.0, 800.0)), None);
    let places = places(&mut fixture);
    show(&mut fixture, places.budget, None);
    let choose = |fixture: &mut Fixture, block: Uuid| {
        fixture.test.answer_picker(Ok(Some(PickedBlock {
            block_id: block,
            block_type: SHOWN_TYPE,
            linked: true,
            name: Some("Chosen".to_owned()),
            placed: false,
            at: None,
        })));
        fixture.settle();
        fixture.test.settle();
    };
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    fixture
        .test
        .snapshot("a_phones_switcher_offers_to_add_to_the_tab");
    fixture.test.click("dock.switcher.add");
    fixture.settle();
    let filter = asked(&fixture);
    assert_eq!(filter.recent, Some(Vec::new()), "the one shown is left out");
    assert_eq!(filter.place, Some(BlockParent::Block(places.budget)));
    choose(&mut fixture, places.minutes);
    assert_eq!(fixture.shown(), vec![places.minutes]);
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.says("This tab") && !fixture.says("Other tabs"),
        "both are documents of the one tab"
    );
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();

    fixture.test.key(Key::K, Modifiers::CTRL);
    fixture.settle();
    let filter = asked(&fixture);
    assert_eq!(filter.recent, Some(vec![places.budget]));
    choose(&mut fixture, places.budget);
    assert_eq!(fixture.shown(), vec![places.budget]);
}
