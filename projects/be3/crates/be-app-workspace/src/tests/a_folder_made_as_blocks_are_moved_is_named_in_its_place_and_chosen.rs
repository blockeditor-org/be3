use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

/// It is listed before the host's list of places has it.
#[test]
fn a_folder_made_as_blocks_are_moved_is_named_in_its_place_and_chosen() {
    let (mut beside, _) = editor_sized(Some(Vec2::new(440.0, 520.0)));
    beside.test.catalog(catalog());
    let places = places(&mut beside);
    let mut fixture = moving(&beside, places.budget, None);
    fixture.test.settle();
    fixture.test.click("picker.places.folder");
    fixture.settle();
    let created = fixture.test.store().created();
    assert!(created.is_empty(), "no place is chosen to make it in");

    fixture
        .test
        .click(format!("picker.places.{}.row", places.trips));
    fixture.settle();
    fixture.test.click("picker.places.folder");
    fixture.settle();
    fixture.test.settle();
    let created = fixture.test.store().created();
    let [made] = created.as_slice() else {
        panic!("one folder is made, not {created:?}");
    };
    let mut trips = fixture.test.store().block(places.trips).unwrap();
    trips.references = created.clone();
    fixture.test.store().add_block(trips);
    fixture.settle();
    fixture
        .test
        .snapshot("a_folder_made_as_blocks_are_moved_is_named_in_its_place");
    fixture.test.key(Key::A, Modifiers::CTRL);
    fixture.test.type_text(&"x".repeat(200));
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    let info = fixture.test.store().block(*made).unwrap();
    assert_eq!(
        info.name().as_deref(),
        Some("New folder"),
        "the name is too long"
    );
    let said = fixture.test.take_reported_failures();
    assert_eq!(said.len(), 1, "and the host says why, once: {said:?}");

    fixture.test.key(Key::F2, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::A, Modifiers::CTRL);
    fixture.test.type_text("Receipts");
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    let info = fixture.test.store().block(*made).unwrap();
    assert_eq!(info.name().as_deref(), Some("Receipts"));
    assert_eq!(info.parent, Some(BlockParent::Block(places.trips)));
    assert_eq!(fixture.test.label("picker.places.move"), "Move to Receipts");

    fixture.test.click("picker.places.move");
    fixture.settle();
    let picked = fixture.test.take_picked().remove(0).unwrap().unwrap();
    assert_eq!(picked.block_id, *made);
}
