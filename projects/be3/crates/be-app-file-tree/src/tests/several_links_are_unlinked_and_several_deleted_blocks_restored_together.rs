use be_sdk_beui::BlockInfo;

use super::*;

#[test]
fn several_links_are_unlinked_and_several_deleted_blocks_restored_together() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let elsewhere = Uuid::from_u128(40);
    let deleted = |id: u128, name: &str| {
        let mut block = named_block(id, PLAIN, elsewhere, name);
        block.deleted = true;
        block
    };
    let links = [
        named_block(5, PLAIN, elsewhere, "First"),
        named_block(6, PLAIN, elsewhere, "Second"),
    ];
    let gone = [deleted(7, "Third"), deleted(8, "Fourth")];
    my_files(&mut fixture, [links.clone(), gone.clone()].concat());
    fixture.settle();

    click_with(&mut fixture, links[0].id, Modifiers::NONE);
    click_with(&mut fixture, links[1].id, Modifiers::SHIFT);
    fixture.test.take_block_commands();
    fixture.open_menu(links[0].id);
    assert!(!fixture.offers("Restore"), "nothing here is deleted");
    fixture.click_item("Unlink");
    let unlinked = |block: &BlockInfo| {
        (
            block.id,
            BlockCommand::Unlink {
                container: MY_FILES.into_bytes(),
            },
        )
    };
    assert_eq!(
        fixture.test.take_block_commands(),
        links.each_ref().map(unlinked)
    );

    click_with(&mut fixture, gone[0].id, Modifiers::NONE);
    click_with(&mut fixture, gone[1].id, Modifiers::SHIFT);
    fixture.test.take_block_commands();
    fixture.choose(gone[1].id, "Restore");
    assert_eq!(
        fixture.test.take_block_commands(),
        gone.each_ref()
            .map(|block| (block.id, BlockCommand::Restore))
    );
}
