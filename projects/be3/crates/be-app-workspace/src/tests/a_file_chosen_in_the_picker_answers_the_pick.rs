use be_sdk_beui::{BlockParent, PickedBlock};

use super::*;

/// An editor's pick opens in the folder its document lies in, and offers what may go into the
/// document: neither the document itself nor a file of a kind it does not take.
#[test]
fn a_file_chosen_in_the_picker_answers_the_pick() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let mut fixture = picking(&fixture, filter(), BlockParent::Block(places.minutes));
    fixture.settle();
    assert!(
        fixture.says("Work"),
        "it opens in the folder the document lies in"
    );
    assert!(
        !fixture
            .test
            .shown(&format!("picker.folder.{}", places.minutes)),
        "a document does not go into itself"
    );

    fixture
        .test
        .click(format!("picker.folder.{}", places.budget));
    fixture.settle();
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(Some(PickedBlock {
            block_id: places.budget,
            block_type: SHOWN_TYPE,
            linked: true,
            name: Some("Budget".to_owned()),
            placed: false,
            at: None,
        }))]
    );
}
