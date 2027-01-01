use be_sdk_beui::{BlockCommand, BlockParent, ImportedBlock, PickedBlock};
use be_sdk_test::HostCall;

use super::*;

#[test]
fn an_import_goes_on_as_another_page_opens() {
    let (mut fixture, _) = editor();
    let mut types = catalog();
    let mut chess = types.templates[0].clone();
    chess.template = "chess".to_owned();
    chess.common = None;
    types.templates.push(chess);
    fixture.test.catalog(types);
    let placing = making_in(BlockParent::Root);
    let mut fixture = picking(&fixture, placing, BlockParent::Block(Uuid::new_v4()));
    fixture.settle();
    fixture.test.take_requests();

    fixture.test.click("picker.new.import");
    fixture.settle();
    let (request, place) = fixture
        .test
        .take_requests()
        .into_iter()
        .find_map(|call| match call {
            HostCall::ImportBlocks { reply, parent, .. } => Some((reply, parent)),
            _ => None,
        })
        .expect("choosing a file asks the host to import one");
    assert_eq!(place, BlockParent::Root, "the import is made where it goes");

    more_kinds(&mut fixture);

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
            placed: Some(BlockParent::Root),
            at: None,
        }))]
    );
    assert!(
        !fixture
            .test
            .take_block_commands()
            .iter()
            .any(|(_, command)| matches!(command, BlockCommand::Place { .. })),
        "so it is not moved"
    );
}
