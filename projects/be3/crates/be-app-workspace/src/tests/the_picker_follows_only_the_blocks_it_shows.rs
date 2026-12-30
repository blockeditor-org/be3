use be_sdk_beui::{BlockParent, Search, SearchHit, SearchResults};

use super::*;

/// The host tells an editor of every change to a block it follows, so the picker lets go of what an
/// earlier text found.
#[test]
fn the_picker_follows_only_the_blocks_it_shows() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let mut fixture = picking(&fixture, filter(), BlockParent::Unfiled);
    fixture.settle();
    let says = |block: Uuid| SearchResults {
        searched: true,
        hits: vec![SearchHit {
            block_id: block,
            key: String::new(),
            snippet: "the budget".to_owned(),
            matches: vec![(4, 10)],
        }],
        ..SearchResults::default()
    };
    let search = |text: &str| Search {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
    };
    let follows = |fixture: &Fixture<PickerRoot>, block| {
        let of = be_sdk_api::BlockQuery::Block(block);
        let watches = fixture.test.block_watches();
        watches
            .into_iter()
            .any(|(_, subject)| subject == be_sdk_api::blocks::BlockSubject::Blocks(of))
    };

    fixture.test.type_text("b");
    fixture.settle();
    fixture.host.set_search(search("b"), says(places.minutes));
    fixture.settle();
    assert!(
        fixture
            .test
            .shown(&format!("picker.content.{}", places.minutes))
    );
    assert!(follows(&fixture, places.minutes));

    fixture.test.type_text("u");
    fixture.settle();
    fixture.host.set_search(search("bu"), says(places.budget));
    fixture.settle();
    assert!(
        fixture
            .test
            .shown(&format!("picker.content.{}", places.budget))
    );
    assert!(follows(&fixture, places.budget));
    assert!(
        !follows(&fixture, places.minutes),
        "what the text before found is followed no longer"
    );
}
