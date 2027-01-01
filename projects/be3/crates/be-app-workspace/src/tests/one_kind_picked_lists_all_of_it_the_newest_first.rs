use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Key;
use be_sdk_beui::{BlockParent, NamedBlock, Search, SearchResults};

use super::*;

/// Someone who remembers no name looks through one kind, a part at a time. The kind pressed again
/// goes back to what was shown lately.
#[test]
fn one_kind_picked_lists_all_of_it_the_newest_first() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let going = || going_from(BlockParent::Block(places.work), vec![places.budget]);
    let beside = fixture;
    let mut fixture = picking(&beside, going(), BlockParent::Unfiled);
    let kinds = vec![SHOWN_TYPE, WorkspaceContent::CONTENT_TYPE, TEMPLATE_TYPE];
    let only_kinds = || SearchResults {
        kinds: kinds.clone(),
        searched: true,
        ..SearchResults::default()
    };
    let everything = || Search {
        most: 0,
        ..typing("")
    };
    fixture.host.set_search(everything(), only_kinds());
    fixture.settle();
    let recent = format!("picker.blocks.{}", places.budget);
    assert!(fixture.test.shown(&recent) && fixture.says("Recent"));
    let only = |kind: Uuid| format!("picker.only.{kind}");
    let [text, note] = [SHOWN_TYPE, TEMPLATE_TYPE].map(|kind| fixture.test.rect_of(&only(kind)));
    assert!(note.right() <= text.left(), "the common kinds come first");
    assert!(!fixture.test.shown(&only(WorkspaceContent::CONTENT_TYPE)));

    let notes = |shown: u128, all: u128| SearchResults {
        names: (0..shown)
            .map(|at| NamedBlock {
                block_id: Uuid::from_u128(0x0c00 + at),
                block_type: TEMPLATE_TYPE,
                name: format!("Note {at}"),
                parent: Some(BlockParent::Unfiled),
                folders: vec!["Unfiled".to_owned()],
                can_edit: true,
            })
            .collect(),
        more: shown < all,
        kinds: kinds.clone(),
        searched: true,
        ..SearchResults::default()
    };
    let newest = |most: u32| Search {
        types: vec![TEMPLATE_TYPE],
        most,
        ..typing("")
    };
    fixture.test.click(only(TEMPLATE_TYPE));
    fixture.settle();
    fixture.host.set_search(newest(50), notes(50, 120));
    fixture.settle();
    assert!(!fixture.test.shown(&recent) && fixture.says("Newest first"));
    let file = |at: u128| format!("picker.blocks.{}", Uuid::from_u128(0x0c00 + at));
    let has = |fixture: &Fixture<PickerRoot>, id: &str| {
        fixture.test.document().find_test_id(id).is_some()
    };
    assert!(has(&fixture, &file(49)) && has(&fixture, "picker.blocks.more"));
    // By the keys, which go on at the first of those it brings.
    let page = |fixture: &mut Fixture<PickerRoot>| {
        for _ in 0..50 {
            fixture.test.key(Key::PageDown, Default::default());
        }
        fixture.test.key(Key::Enter, Default::default());
        fixture.settle();
    };
    page(&mut fixture);
    fixture.host.set_search(newest(250), notes(120, 120));
    fixture.settle();
    assert!(has(&fixture, &file(119)) && !has(&fixture, "picker.blocks.more"));
    fixture.test.key(Key::Enter, Default::default());
    fixture.settle();
    let picked = fixture.test.take_picked();
    assert!(
        matches!(&picked[..], [Ok(Some(picked))] if picked.block_id == Uuid::from_u128(0x0c00 + 50)),
        "the first new one: {picked:?}"
    );

    let mut fixture = picking(&beside, going(), BlockParent::Unfiled);
    fixture.host.set_search(everything(), only_kinds());
    fixture.settle();
    fixture.test.click(only(TEMPLATE_TYPE));
    fixture.settle();
    fixture.test.type_text("zebra");
    let none = SearchResults {
        kinds: kinds.clone(),
        searched: true,
        ..SearchResults::default()
    };
    let striped = Search {
        types: vec![TEMPLATE_TYPE],
        ..typing("zebra")
    };
    fixture.host.set_search(striped.clone(), none.clone());
    fixture.settle();
    let told = fixture.test.label("picker.told");
    assert_eq!(told, "No file is named so or says so.");
    let unread = SearchResults {
        unread: true,
        ..none
    };
    fixture.host.set_search(striped, unread);
    fixture.settle();
    assert_eq!(
        fixture.test.label("picker.told"),
        "Not every file that says so was looked at. Type more to find one."
    );
    for _ in 0..5 {
        fixture.test.key(Key::Backspace, Default::default());
    }
    fixture.test.click(only(TEMPLATE_TYPE));
    fixture.settle();
    assert!(fixture.test.shown(&recent));
}
