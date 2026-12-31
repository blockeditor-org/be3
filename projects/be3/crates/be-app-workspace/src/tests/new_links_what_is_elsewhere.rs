use be_sdk_beui::{BlockParent, NamedBlock, SearchResults};

use super::*;

/// What New links in its place is not what is there. It makes nothing, which is what it came from.
#[test]
fn new_links_what_is_elsewhere() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let placing = making_in(BlockParent::Block(places.work));
    let mut fixture = picking(&fixture, placing, BlockParent::Unfiled);
    fixture.settle();
    more_kinds(&mut fixture);
    fixture.test.click("picker.link");
    fixture.test.settle();
    assert!(fixture.says("Link in Work"));
    fixture.test.click("picker.search");
    let named = |block_id: Uuid, parent: Uuid| NamedBlock {
        block_id,
        block_type: SHOWN_TYPE,
        name: "Budget".to_owned(),
        parent: Some(BlockParent::Block(parent)),
        folders: Vec::new(),
    };
    let elsewhere = Uuid::new_v4();
    fixture.host.set_search(
        typing("budget"),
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
    assert!(!fixture.test.shown("picker.create"));
    fixture.test.click(format!("picker.named.{elsewhere}"));
    fixture.settle();
    let picked = fixture.test.take_picked();
    assert!(
        matches!(picked.as_slice(), [Ok(Some(picked))] if picked.linked),
        "answered {picked:?}"
    );
}
