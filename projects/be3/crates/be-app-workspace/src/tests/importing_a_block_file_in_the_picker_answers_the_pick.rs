use be_sdk_beui::{BlockParent, ImportedBlock, PickedBlock};
use be_sdk_test::HostCall;

use super::*;

#[test]
fn importing_a_block_file_in_the_picker_answers_the_pick() {
    let (fixture, _) = editor();
    let parent = Uuid::new_v4();
    let mut fixture = picking(&fixture, filter(), BlockParent::Block(parent));
    fixture.settle();
    fixture.test.take_requests();

    fixture.test.click("picker.new.import");
    fixture.settle();

    let imports: Vec<_> = fixture
        .test
        .take_requests()
        .into_iter()
        .filter_map(|call| match call {
            HostCall::ImportBlocks { reply, parent, .. } => Some((reply, parent)),
            _ => None,
        })
        .collect();
    let [(request, place)]: [_; 1] = imports.try_into().unwrap_or_else(|imports: Vec<_>| {
        panic!("choosing a file asks the host to import one, asked {imports:?}")
    });
    assert_eq!(
        place,
        BlockParent::Block(parent),
        "the import lands where a created block would"
    );
    assert!(fixture.says("Importing…"), "the picker waits for the file");

    fixture.test.answer(request, Ok(None));
    fixture.settle();
    assert!(
        fixture.says("Import a file…"),
        "cancelling the file picker leaves the menu open to try again"
    );
    assert!(fixture.test.take_picked().is_empty());

    fixture.test.click("picker.new.import");
    fixture.settle();
    let request = fixture
        .test
        .take_requests()
        .into_iter()
        .find_map(|call| match call {
            HostCall::ImportBlocks { reply, .. } => Some(reply),
            _ => None,
        })
        .expect("choosing again asks again");
    let imported = Uuid::new_v4();
    fixture.test.answer(
        request,
        Ok(Some(ImportedBlock {
            block_id: imported,
            block_type: SHOWN_TYPE,
            name: Some("Notes".to_owned()),
        })),
    );
    fixture.settle();

    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(Some(PickedBlock {
            block_id: imported,
            block_type: SHOWN_TYPE,
            linked: false,
            name: Some("Notes".to_owned()),
            placed: None,
            at: None,
        }))]
    );
    assert!(
        !fixture.test.shown("picker.new.import"),
        "an answered pick closes the menu"
    );
}
