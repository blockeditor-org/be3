use be_sdk_beui::{BlockCommand, BlockParent, CreationProgress, PickedBlock};

use super::*;

#[test]
fn what_new_makes_goes_where_it_was_asked_for() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let asked = BlockParent::Block(Uuid::new_v4());
    let mut fixture = picking(&fixture, making_in(BlockParent::Block(places.q4)), asked);
    fixture.settle();
    assert!(fixture.says("New in Q4"), "it says where it makes");
    let keyboard = fixture.test.document().input().focused();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    assert!(
        keyboard.is_some() && fixture.test.document().input().focused() == keyboard,
        "the press leaves the keyboard with the name, for a screen keyboard to stay up"
    );
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_child_commits()
            .into_iter()
            .map(|(_, parent, name)| (parent, name))
            .collect::<Vec<_>>(),
        vec![(asked, None)],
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
        "the new block is placed where it was asked for"
    );
}
