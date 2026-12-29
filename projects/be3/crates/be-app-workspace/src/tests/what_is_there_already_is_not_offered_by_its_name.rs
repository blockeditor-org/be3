use be_sdk_beui::{BlockParent, NamedBlock, Search, SearchResults};

use super::*;

/// To put a file somewhere, those there already are left out by name as they are in the folder.
#[test]
fn what_is_there_already_is_not_offered_by_its_name() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let mut placing = filter();
    placing.place = Some(BlockParent::Block(places.work));
    let mut fixture = picking(&fixture, placing, BlockParent::Block(places.work));
    fixture.settle();
    let named = |block_id: Uuid, parent: Uuid| NamedBlock {
        block_id,
        block_type: SHOWN_TYPE,
        name: "Budget".to_owned(),
        parent: Some(BlockParent::Block(parent)),
        folders: Vec::new(),
    };
    let elsewhere = Uuid::new_v4();
    fixture.host.set_search(
        Search {
            text: "budget".to_owned(),
            within: None,
            types: Vec::new(),
        },
        SearchResults {
            names: vec![
                named(places.budget, places.work),
                named(elsewhere, places.trips),
            ],
            searched: true,
            ..SearchResults::default()
        },
    );
    fixture.test.type_text("budget");
    fixture.settle();
    assert!(fixture.test.shown(&format!("picker.named.{elsewhere}")));
    assert!(
        !fixture
            .test
            .shown(&format!("picker.named.{}", places.budget))
    );
}
