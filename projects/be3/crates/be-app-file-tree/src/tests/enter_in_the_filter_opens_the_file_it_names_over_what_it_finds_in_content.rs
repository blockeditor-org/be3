use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, Search, SearchHit, SearchResults};

use super::*;

#[test]
fn enter_in_the_filter_opens_the_file_it_names_over_what_it_finds_in_content() {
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
    fixture.test.type_text("note");
    fixture.settle();
    fixture.host.set_search(
        Search {
            text: "note".to_owned(),
            within: None,
        },
        SearchResults {
            hits: found
                .iter()
                .map(|info| SearchHit {
                    block: info.id,
                    key: String::new(),
                    matches: Vec::new(),
                    snippet: "A note".to_owned(),
                })
                .collect(),
            complete: true,
        },
    );
    fixture.settle();

    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::ArrowDown, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    let opened: Vec<_> = fixture
        .test
        .take_opens()
        .into_iter()
        .map(|open| open.block_id)
        .collect();
    assert_eq!(
        opened,
        [found[1].id, found[0].id],
        "the file whose name matches, then the first hit, one arrow down"
    );
}
