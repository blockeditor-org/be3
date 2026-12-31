use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, Search, SearchHit, SearchResults};

use super::*;

#[test]
fn arrows_from_the_filter_open_what_it_finds_in_content() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let text = Uuid::from_u128(7);
    let found = [(3, "Plan"), (5, "Notes")].map(|(id, name)| {
        let id = Uuid::from_u128(id);
        let mut info = BlockInfo::new(id, text, BlockParent::Block(MY_FILES));
        info.set_intrinsic_name(name.to_owned());
        fixture
            .host
            .set_blocks(BlockQuery::Block(id), vec![info.clone()]);
        info
    });
    my_files(&mut fixture, found.to_vec());
    fixture.test.click("file-tree.filter");
    fixture.settle();
    fixture.test.type_text("launch");
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert!(
        fixture.test.take_opens().is_empty(),
        "nothing is found yet for Enter to open"
    );
    fixture.host.set_search(
        Search {
            text: "launch".to_owned(),
            within: None,
            types: Vec::new(),
            most: 50,
        },
        SearchResults {
            searched: true,
            hits: found
                .iter()
                .map(|info| SearchHit {
                    block_id: info.id,
                    key: String::new(),
                    matches: Vec::new(),
                    snippet: "The launch".to_owned(),
                })
                .collect(),
            complete: true,
            ..SearchResults::default()
        },
    );
    fixture.settle();

    fixture.test.key(Key::ArrowDown, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    let opened: Vec<_> = fixture
        .test
        .take_opens()
        .into_iter()
        .map(|open| (open.block_id, open.keyboard))
        .collect();
    assert_eq!(
        opened,
        [(found[1].id, true)],
        "the second hit, one arrow down, to go on in"
    );

    fixture.test.key(Key::Tab, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert!(
        fixture.test.take_opens().is_empty(),
        "the hits are no Tab stops after the field"
    );
}
