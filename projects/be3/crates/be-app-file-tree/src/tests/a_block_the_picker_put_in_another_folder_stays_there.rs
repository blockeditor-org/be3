use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockInfo, BlockParent, PickedBlock};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_block_the_picker_put_in_another_folder_stays_there() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let folder = Uuid::from_u128(2);
    let mut projects = BlockInfo::new(
        folder,
        FolderContent::CONTENT_TYPE,
        BlockParent::Block(MY_FILES),
    );
    projects.set_intrinsic_name("Projects".to_owned());
    my_files(&mut fixture, vec![projects]);
    fixture.settle();
    fixture.test.click(format!("file-tree.{folder}.row"));
    fixture.settle();
    fixture.test.click("file-tree.new");
    fixture.settle();
    fixture.test.take_block_commands();

    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: Uuid::from_u128(11),
        block_type: Uuid::from_u128(7),
        linked: false,
        name: None,
        placed: Some(BlockParent::Block(MY_FILES)),
        at: None,
    })));
    fixture.settle();
    let placed: Vec<_> = fixture
        .test
        .take_block_commands()
        .into_iter()
        .filter_map(|(_, command)| match command {
            BlockCommand::Place { parent, .. } => Some(parent),
            _ => None,
        })
        .collect();
    assert_eq!(
        placed,
        [BlockParent::Block(MY_FILES)],
        "not in the folder New was pressed in, which the person went out of"
    );
}
