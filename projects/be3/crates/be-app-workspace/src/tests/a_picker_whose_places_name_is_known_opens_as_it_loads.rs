use be_sdk_beui::{BlockInfo, BlockLocation, BlockParent, BlockQuery};

use super::*;

/// The place's name was heard elsewhere, in a listing, so the menu waits for nothing.
#[test]
fn a_picker_whose_places_name_is_known_opens_as_it_loads() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let place = Uuid::from_u128(0x0b47);
    let within = BlockLocation::Block(place.into_bytes());
    let mut listed = BlockInfo::new(place, Uuid::nil(), BlockParent::Root);
    listed.set_name("Drafts");
    fixture.host.set_blocks(BlockQuery::Shared, vec![listed]);
    let mut placing = filter();
    placing.place = Some(within);
    let mut fixture = picking(&fixture, placing, within);
    fixture.settle();
    assert!(
        fixture.test.shown("picker.location"),
        "the menu shows while its place is still being read"
    );
}
