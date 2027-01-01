use be_sdk_beui::{BlockParent, NamedBlock, Search, SearchResults};

use super::*;

/// New asks for neither what is in its place nor what that lies in. It makes nothing, which is what
/// it came from.
#[test]
fn new_links_what_is_elsewhere() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let work = BlockParent::Block(places.work);
    let mut fixture = picking(&fixture, making_in(work), BlockParent::Unfiled);
    fixture.settle();
    more_kinds(&mut fixture);
    fixture.test.click("picker.link");
    fixture.test.settle();
    assert!(fixture.says("Link in Work"));
    fixture.test.click("picker.search");
    let elsewhere_as = |text: &str| Search {
        except: vec![places.work, places.space],
        outside: Some(work),
        ..typing(text)
    };
    for (listing, says) in [(true, "still being listed"), (false, "Nothing here yet.")] {
        let none = SearchResults {
            listing,
            searched: true,
            ..SearchResults::default()
        };
        fixture.host.set_search(elsewhere_as(""), none);
        fixture.settle();
        assert!(fixture.test.label("picker.told").contains(says), "{says}");
    }
    let elsewhere = Uuid::new_v4();
    let found = SearchResults {
        names: vec![NamedBlock {
            block_id: elsewhere,
            block_type: SHOWN_TYPE,
            name: "Budget".to_owned(),
            parent: Some(BlockParent::Block(places.trips)),
            folders: Vec::new(),
            can_edit: true,
        }],
        searched: true,
        ..SearchResults::default()
    };
    fixture.host.set_search(elsewhere_as("budget"), found);
    fixture.test.type_text("budget");
    fixture.settle();
    assert!(!fixture.test.shown("picker.create"));
    fixture.test.click(format!("picker.named.{elsewhere}"));
    fixture.settle();
    let picked = fixture.test.take_picked();
    assert!(
        matches!(picked.as_slice(), [Ok(Some(picked))] if picked.linked),
        "answered {picked:?}"
    );
}
