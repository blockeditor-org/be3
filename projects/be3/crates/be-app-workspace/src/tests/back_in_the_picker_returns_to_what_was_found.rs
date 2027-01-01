use be_sdk_beui::beui::{BackEdge, BackGesture, Input};
use be_sdk_beui::{BlockParent, NamedBlock, SearchResults};

use super::*;

/// What is not there is made from the search with the name typed, so back leads to what was found,
/// the page moving with the gesture.
#[test]
fn back_in_the_picker_returns_to_what_was_found() {
    let (mut fixture, _) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let going = going_from(BlockParent::Block(places.trips), vec![places.minutes]);
    let mut fixture = picking_with(&fixture, going, BlockParent::Unfiled, Some(0));
    fixture.test.settle();
    fixture.host.set_search(
        typing("budget"),
        SearchResults {
            names: vec![NamedBlock {
                block_id: places.budget,
                block_type: SHOWN_TYPE,
                name: "Budget".to_owned(),
                parent: Some(BlockParent::Block(places.work)),
                folders: vec!["Team space".to_owned(), "Work".to_owned()],
                can_edit: true,
            }],
            searched: true,
            ..SearchResults::default()
        },
    );
    fixture.test.type_text("budget");
    fixture.settle();
    let found = format!("picker.named.{}", places.budget);
    fixture.test.click("picker.create.named");
    fixture.test.settle();
    assert!(fixture.says("New in Trips") && !fixture.test.shown(&found));
    assert!(fixture.says("budget"), "the name typed is the new one's");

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
        fixture.test.shown(&found) && !fixture.says("New in Trips"),
        "back is at what was found"
    );
    assert!(fixture.test.take_picked().is_empty());
}
