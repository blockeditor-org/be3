use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, Search, SearchHit, SearchResults};

use super::*;

/// The filter scrolls away with the rows, and what is typed brings it back: neither the hits, nor the
/// file beneath them that Enter opens, take its place.
#[test]
fn what_is_typed_in_the_filter_keeps_it_in_view_above_many_hits() {
    let mut fixture = editor_sized(Some(Vec2::new(320.0, 400.0)));
    containers_hold_blocks(&mut fixture);
    let text = Uuid::from_u128(7);
    let info = |id: u128, name: String| {
        let id = Uuid::from_u128(id);
        let mut info = BlockInfo::new(id, text, BlockParent::Block(MY_FILES));
        info.set_intrinsic_name(name);
        let query = BlockQuery::Block(id);
        fixture.host.set_blocks(query, vec![info.clone()]);
        info
    };
    let named = info(100, "Budget".to_owned());
    let mut files: Vec<_> = (0..12)
        .map(|at| info(200 + at, format!("Note {at}")))
        .collect();
    files.push(named.clone());
    my_files(&mut fixture, files.clone());
    fixture.test.click("file-tree.filter");
    fixture.settle();
    for (at, letter) in ["b", "u", "d"].into_iter().enumerate() {
        fixture.test.type_text(letter);
        fixture.settle();
        let hits = files[..12].iter().map(|info| SearchHit {
            block_id: info.id,
            key: String::new(),
            matches: Vec::new(),
            snippet: "The budget".to_owned(),
        });
        fixture.host.set_search(
            Search {
                text: "bud"[..=at].to_owned(),
                within: None,
                types: Vec::new(),
                most: 50,
            },
            SearchResults {
                searched: true,
                hits: hits.collect(),
                complete: true,
                ..SearchResults::default()
            },
        );
        fixture.settle();
        fixture.test.settle();
        assert!(fixture.says("1 by name, 12 in content"));
        let filter = fixture.test.rect_of("file-tree.filter");
        assert!(
            filter.top() >= 0.0 && filter.bottom() <= 400.0,
            "at {letter} what is typed in is in view: {filter:?}"
        );
        fixture.test.wheel("file-tree.content-hits", 150, 0);
        fixture.settle();
        assert!(fixture.test.rect_of("file-tree.filter").bottom() < 0.0);
    }
}
