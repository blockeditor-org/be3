use be_sdk_beui::{BlockLocation, BlockQuery};

use super::*;

#[test]
fn a_picker_whose_place_cannot_be_read_still_opens() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let place = Uuid::from_u128(0x0b46);
    let within = BlockLocation::Block(place.into_bytes());
    let mut placing = filter();
    placing.place = Some(within);
    let mut fixture = picking(&fixture, placing, within);
    fixture
        .host
        .fail_blocks(BlockQuery::Block(place), "Offline".to_owned());
    fixture.settle();
    assert!(
        fixture.test.shown("picker.location"),
        "the menu shows though its place has no name"
    );
}
