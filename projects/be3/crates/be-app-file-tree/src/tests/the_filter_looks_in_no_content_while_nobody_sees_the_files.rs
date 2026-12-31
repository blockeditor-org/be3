use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, Search, SearchHit, SearchResults};

use super::*;

/// As of a page of theirs that another lies over: what it found stays until it is seen again.
#[test]
fn the_filter_looks_in_no_content_while_nobody_sees_the_files() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let week = Uuid::from_u128(3);
    let mut named = BlockInfo::new(week, Uuid::from_u128(7), BlockParent::Block(MY_FILES));
    named.set_intrinsic_name("Week".to_owned());
    fixture
        .host
        .set_blocks(BlockQuery::Block(week), vec![named.clone()]);
    my_files(&mut fixture, vec![named]);
    let answer = |fixture: &Fixture, hits: Vec<SearchHit>| {
        let search = Search {
            text: "l".to_owned(),
            within: None,
            types: Vec::new(),
            most: 50,
        };
        let found = SearchResults {
            hits,
            searched: true,
            complete: true,
            ..SearchResults::default()
        };
        fixture.host.set_search(search, found);
    };
    let hit = SearchHit {
        block_id: week,
        key: String::new(),
        matches: vec![(2, 3)],
        snippet: "A launch".to_owned(),
    };
    let row = format!("file-tree.hit.{week}");
    fixture.test.click("file-tree.filter");
    fixture.settle();
    fixture.test.type_text("l");
    answer(&fixture, vec![hit]);
    fixture.settle();
    assert!(fixture.test.shown(&row));

    fixture.test.presence_visible(false);
    answer(&fixture, Vec::new());
    fixture.settle();
    assert!(fixture.test.shown(&row));
    fixture.test.presence_visible(true);
    answer(&fixture, Vec::new());
    fixture.settle();
    assert!(!fixture.test.shown(&row));
}
