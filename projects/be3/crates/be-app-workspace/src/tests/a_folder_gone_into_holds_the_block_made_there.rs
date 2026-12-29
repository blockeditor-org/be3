use be_sdk_beui::{BlockCommand, BlockParent, CreationProgress, PickedBlock};

use super::*;

#[test]
fn a_folder_gone_into_holds_the_block_made_there() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let mut placing = filter();
    placing.place = Some(BlockParent::Block(places.work));
    let asked = Uuid::new_v4();
    let mut fixture = picking(&fixture, placing, BlockParent::Block(asked));
    fixture.settle();
    assert!(
        fixture.says("Work"),
        "the list names the folder it makes in"
    );

    fixture.test.click(format!("picker.folder.{}", places.q4));
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.says("New in Q4"),
        "going into a folder makes new blocks there"
    );
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_child_commits()
            .into_iter()
            .map(|(_, parent, name)| (parent, name))
            .collect::<Vec<_>>(),
        vec![(BlockParent::Block(asked), None)],
        "the block is made with the name its type gives it"
    );

    let created = Uuid::new_v4();
    report_creation(&mut fixture, CreationProgress::Created(created));
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(Some(PickedBlock {
            block_id: created,
            block_type: TEMPLATE_TYPE,
            linked: false,
            name: None,
            placed: Some(BlockParent::Block(places.q4)),
            at: None,
        }))]
    );
    assert!(
        fixture
            .test
            .take_block_commands()
            .iter()
            .any(|(block, command)| *block == created
                && matches!(command, BlockCommand::Place { parent, .. } if *parent == BlockParent::Block(places.q4))),
        "the new block is placed in the folder gone into"
    );
}
