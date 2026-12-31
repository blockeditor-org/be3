use be_sdk_beui::beui::styled::ThemeKind;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{
    BlockInfo, BlockParent, BlockQuery, Preferences, Search, SearchHit, SearchResults,
};

use super::*;

#[test]
#[allow(clippy::single_range_in_vec_init)] // a list of ranges, which here holds one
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
    fixture.test.type_text("zz");
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture.opened(),
        Vec::<Uuid>::new(),
        "no name matches, and the content is still searched"
    );
    fixture.test.key(Key::A, Modifiers::CTRL);
    fixture.test.type_text("note");
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture.opened(),
        [found[1].id],
        "a name that matches waits for nothing"
    );
    let named = fixture
        .test
        .document()
        .accessibility_view()
        .is_some_and(|view| {
            view.nodes()
                .any(|node| node.label() == Some("1 match. Enter opens Notes"))
        });
    assert!(named, "what Enter opens is said");
    fixture.host.set_search(
        Search {
            text: "note".to_owned(),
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
                    matches: vec![(2, 6)],
                    snippet: "A note".to_owned(),
                })
                .collect(),
            complete: true,
            ..SearchResults::default()
        },
    );
    fixture.settle();
    assert!(fixture.says("1 by name, 2 in content"));
    for (theme, painting) in [
        (ThemeKind::Light, "what_enter_opens_in_light"),
        (ThemeKind::EPaper, "what_enter_opens_on_e_paper"),
    ] {
        fixture.test.set_preferences(Preferences {
            theme,
            ..Preferences::default()
        });
        fixture.settle();
        fixture.test.snapshot(painting);
    }

    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::ArrowDown, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture.opened(),
        [found[1].id, found[0].id],
        "the file whose name matches, then the first hit, one arrow down"
    );
}
