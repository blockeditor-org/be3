use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockParent, NamedBlock, PickedBlock, SearchResults};

use super::*;

/// With nothing typed an editor's pick lists the newest beneath what it may make, but neither the
/// document itself nor what holds it.
#[test]
fn a_file_chosen_in_the_picker_answers_the_pick() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let mut fixture = picking(&fixture, filter(), BlockParent::Block(places.minutes));
    let named = |block_id: Uuid, block_type: Uuid, name: &str, parent: Uuid| NamedBlock {
        block_id,
        block_type,
        name: name.to_owned(),
        parent: Some(BlockParent::Block(parent)),
        folders: vec!["Team space".to_owned(), "Work".to_owned()],
    };
    let folder = FolderContent::CONTENT_TYPE;
    fixture.host.set_search(
        typing(""),
        SearchResults {
            names: vec![
                named(places.minutes, SHOWN_TYPE, "Minutes", places.work),
                named(places.budget, SHOWN_TYPE, "Budget", places.work),
                named(places.work, folder, "Work", places.space),
            ],
            searched: true,
            ..SearchResults::default()
        },
    );
    fixture.settle();
    let row = |block: Uuid| format!("picker.blocks.{block}");
    assert!(
        !fixture.test.shown(&row(places.minutes)) && !fixture.test.shown(&row(places.work)),
        "a document does not go into itself"
    );
    assert!(
        fixture
            .test
            .label(&row(places.budget))
            .contains("Team space / Work"),
        "it says where it lies"
    );

    fixture.test.click(row(places.budget));
    fixture.settle();
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(Some(PickedBlock {
            block_id: places.budget,
            block_type: SHOWN_TYPE,
            linked: true,
            name: Some("Budget".to_owned()),
            placed: None,
            at: None,
        }))]
    );
}
