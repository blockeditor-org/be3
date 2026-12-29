use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{BackEdge, BackGesture, Input};
use be_sdk_beui::{BlockParent, NamedBlock, Search, SearchResults};
use be_type_workspace::FolderContent;

use super::*;

/// A folder found by its name is gone into from what was found, so back leads there, with what was
/// typed, the page moving with the gesture. Its arrow goes to the folder it lies in.
#[test]
fn back_in_the_picker_returns_to_what_was_found() {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let mut going = filter();
    going.recent = Some(vec![places.minutes]);
    going.place = Some(BlockParent::Block(places.trips));
    let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, Some(0));
    fixture.test.settle();
    fixture.host.set_search(
        Search {
            text: "q4".to_owned(),
            within: None,
            types: Vec::new(),
        },
        SearchResults {
            names: vec![NamedBlock {
                block_id: places.q4,
                block_type: FolderContent::CONTENT_TYPE,
                name: "Q4".to_owned(),
                parent: Some(BlockParent::Block(places.work)),
                folders: vec!["Team space".to_owned(), "Work".to_owned()],
            }],
            searched: true,
            ..SearchResults::default()
        },
    );
    fixture.test.type_text("q4");
    fixture.settle();
    let found = format!("picker.named.{}", places.q4);
    fixture.test.click(&found);
    fixture.test.settle();
    assert!(fixture.says("New in Q4") && !fixture.test.shown(&found));

    fixture.test.step(vec![
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        }),
        Input::Back(BackGesture::Progressed(1.0)),
    ]);
    let beneath = {
        let document = fixture.test.document();
        let row = document.find_test_id(&found);
        row.and_then(|row| document.node_rect(row))
    };
    assert!(
        beneath.is_some_and(|row| row.is_positive()),
        "what was found shows beneath: {beneath:?}"
    );
    fixture
        .test
        .snapshot("swiping_back_in_the_picker_shows_what_was_found_beneath");
    fixture.test.step(vec![Input::Back(BackGesture::Invoked)]);
    fixture.test.settle();
    assert!(
        fixture.test.shown(&found) && !fixture.says("New in Q4"),
        "back is at what was found"
    );

    fixture.test.click(&found);
    fixture.test.settle();
    fixture.test.click("picker.out");
    fixture.test.settle();
    assert!(
        fixture.says("New in Work"),
        "the arrow goes to the folder it lies in"
    );
    for _ in 0..2 {
        fixture.test.back();
        fixture.test.settle();
    }
    assert!(fixture.test.shown(&found));
    assert!(fixture.test.take_picked().is_empty());
}
