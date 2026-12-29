use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{
    BlockParent, NamedBlock, PickedBlock, Search, SearchHit, SearchLocation, SearchResults,
};

use super::*;

#[test]
fn what_is_typed_in_the_picker_finds_files_and_names_new_ones() {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(520.0, 560.0)));
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let going = || {
        let mut going = filter();
        going.recent = Some(vec![places.minutes]);
        going.place = Some(BlockParent::Block(places.work));
        going
    };
    let search = |text: &str| Search {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
    };
    let names = SearchResults {
        names: vec![NamedBlock {
            block_id: places.budget,
            block_type: SHOWN_TYPE,
            name: "Budget".to_owned(),
            parent: Some(BlockParent::Block(places.work)),
            folders: vec!["Team space".to_owned(), "Work".to_owned()],
        }],
        listing: true,
        ..SearchResults::default()
    };
    let all = SearchResults {
        listing: false,
        searched: true,
        hits: vec![SearchHit {
            block_id: places.minutes,
            key: String::new(),
            snippet: "We went over the budget twice".to_owned(),
            matches: vec![(17, 23)],
        }],
        complete: true,
        ..names.clone()
    };

    let beside = fixture;
    let mut fixture = picking(&beside, going(), BlockParent::Unfiled);
    fixture.settle();
    fixture.test.type_text("budget");
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert!(
        fixture.test.take_picked().is_empty(),
        "Enter chooses none of the rows of the text before"
    );
    fixture.host.set_search(search("budget"), names);
    fixture.settle();
    assert!(
        fixture
            .test
            .label("picker.told")
            .contains("still being listed"),
        "it says that more may be found"
    );
    let named = format!("picker.named.{}", places.budget);
    let row = fixture.test.rect_of(&named);
    fixture.host.set_search(search("budget"), all);
    fixture.settle();
    assert!(!fixture.test.shown("picker.told"));
    assert_eq!(fixture.test.rect_of(&named), row, "the rows stay in place");
    fixture
        .test
        .snapshot("what_is_typed_in_the_picker_finds_files_and_names_new_ones");
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    let picked = |at: Option<SearchLocation>, block_id: Uuid, name: &str| {
        vec![Ok(Some(PickedBlock {
            block_id,
            block_type: SHOWN_TYPE,
            linked: true,
            name: Some(name.to_owned()),
            placed: None,
            at,
        }))]
    };
    assert_eq!(
        fixture.test.take_picked(),
        picked(None, places.budget, "Budget"),
        "Enter goes to the file so named, not to a new one"
    );

    let mut fixture = picking(&beside, going(), BlockParent::Unfiled);
    fixture.settle();
    fixture.host.set_search(
        search("budget"),
        SearchResults {
            searched: true,
            hits: vec![SearchHit {
                block_id: places.minutes,
                key: String::new(),
                snippet: "the budget".to_owned(),
                matches: vec![(4, 10)],
            }],
            ..SearchResults::default()
        },
    );
    fixture.test.type_text("budget");
    fixture.settle();
    fixture
        .test
        .click(format!("picker.content.{}", places.minutes));
    fixture.settle();
    let at = SearchLocation {
        key: String::new(),
        text: "budget".to_owned(),
    };
    assert_eq!(
        fixture.test.take_picked(),
        picked(Some(at), places.minutes, "Minutes"),
        "one that says it is gone to at its words"
    );

    let mut fixture = picking(&beside, going(), BlockParent::Unfiled);
    fixture.settle();
    fixture.test.type_text("budget");
    for (listing, searched) in [(false, false), (true, true)] {
        let none = SearchResults {
            listing,
            searched,
            ..SearchResults::default()
        };
        fixture.host.set_search(search("budget"), none);
        fixture.settle();
        assert!(fixture.test.shown("picker.new"));
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.settle();
        assert!(
            fixture.test.children().is_empty() && fixture.test.take_picked().is_empty(),
            "Enter makes none while a file so named may still be found"
        );
    }
    fixture.host.set_search(
        search("budget"),
        SearchResults {
            searched: true,
            ..SearchResults::default()
        },
    );
    fixture.settle();
    fixture
        .test
        .click(format!("picker.new.named.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture.settle();
    let named: Vec<_> = fixture.test.take_child_commits();
    let named: Vec<_> = named.into_iter().map(|(_, _, name)| name).collect();
    assert_eq!(
        named,
        [Some("budget".to_owned())],
        "a new one has the name typed"
    );
}
