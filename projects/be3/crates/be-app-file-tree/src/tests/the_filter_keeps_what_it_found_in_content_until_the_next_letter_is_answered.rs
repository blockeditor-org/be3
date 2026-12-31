use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, Search, SearchHit, SearchResults};

use super::*;

#[test]
fn the_filter_keeps_what_it_found_in_content_until_the_next_letter_is_answered() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let week = Uuid::from_u128(3);
    let mut named = BlockInfo::new(week, Uuid::from_u128(7), BlockParent::Block(MY_FILES));
    named.set_intrinsic_name("Week".to_owned());
    fixture
        .host
        .set_blocks(BlockQuery::Block(week), vec![named.clone()]);
    my_files(&mut fixture, vec![named]);
    let answer = |fixture: &Fixture, text: &str, hits: Vec<SearchHit>, searched: bool| {
        let search = Search {
            text: text.to_owned(),
            within: None,
            types: Vec::new(),
            most: 50,
        };
        let found = SearchResults {
            hits,
            searched,
            complete: true,
            ..SearchResults::default()
        };
        fixture.host.set_search(search, found);
    };
    let hit = |matched: u32| SearchHit {
        block_id: week,
        key: String::new(),
        matches: vec![(2, 2 + matched)],
        snippet: "A launch".to_owned(),
    };
    let row = format!("file-tree.hit.{week}");

    fixture.test.click("file-tree.filter");
    fixture.settle();
    fixture.test.type_text("l");
    answer(&fixture, "l", vec![hit(1)], true);
    fixture.settle();
    assert!(fixture.test.shown(&row));

    fixture.test.type_text("a");
    assert!(fixture.test.shown(&row), "nothing goes before the answer");
    assert!(fixture.says("in content"));
    answer(&fixture, "la", Vec::new(), false);
    fixture.settle();
    assert!(
        fixture.test.shown(&row),
        "nor with the names, which are answered first"
    );
    answer(&fixture, "la", Vec::new(), true);
    fixture.settle();
    assert!(!fixture.test.shown(&row));
    assert!(fixture.says("Nothing matches"));

    fixture.test.type_text("x");
    assert!(fixture.says("Nothing matches"), "nor does what is said");
    for _ in 0.."lax".len() {
        fixture.test.key(Key::Backspace, Modifiers::NONE);
    }
    fixture.settle();
    assert!(!fixture.says("Nothing matches"));
    fixture.test.type_text("z");
    fixture.settle();
    assert!(!fixture.says("Nothing matches"), "a new filter starts anew");
}
