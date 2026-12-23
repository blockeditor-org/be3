use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};

use super::*;

#[test]
fn several_rows_dropped_into_a_folder_or_moved_to_a_workspace_all_go_there() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let folder = folder_of(&mut fixture, 4, "Folder", Vec::new());
    let first = named_block(5, PLAIN, MY_FILES, "First");
    let second = named_block(6, PLAIN, MY_FILES, "Second");
    let mut mine = files_workspace(
        &fixture.host,
        &[folder.clone(), first.clone(), second.clone()],
    );
    mine.set_name("My files");
    let mut team = BlockInfo::new(
        Uuid::from_u128(9),
        WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
    );
    team.set_name("Team");
    fixture
        .host
        .set_blocks(BlockQuery::Roots, vec![mine, team.clone()]);
    fixture.settle();
    fixture.host.set_blocks(
        BlockQuery::References(MY_FILES),
        vec![folder.clone(), first.clone(), second.clone()],
    );
    fixture.settle();
    click_with(&mut fixture, first.id, Modifiers::NONE);
    click_with(&mut fixture, second.id, Modifiers::CTRL);
    fixture.test.take_block_commands();
    let moved = |block: &BlockInfo, destination: Uuid| {
        (
            block.id,
            BlockCommand::Move {
                block_type: PLAIN.into_bytes(),
                source: BlockParent::Block(MY_FILES).encode(),
                destination: destination.into_bytes(),
                is_reference: false,
            },
        )
    };

    fixture.lift(first.id);
    let middle = fixture.row(folder.id).center();
    assert!(fixture.carry(middle));
    fixture.put_down(middle);
    assert_eq!(
        fixture.test.take_block_commands(),
        [moved(&first, folder.id), moved(&second, folder.id)]
    );

    click_with(&mut fixture, first.id, Modifiers::NONE);
    click_with(&mut fixture, second.id, Modifiers::CTRL);
    fixture.test.take_block_commands();
    fixture.open_menu(second.id);
    fixture.click_item("Move to");
    fixture.test.click(format!("file-tree.move-to.{}", team.id));
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        [moved(&first, team.id), moved(&second, team.id)]
    );
}
