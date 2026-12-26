use super::*;

#[test]
fn the_menu_of_one_of_several_selected_rows_acts_on_them_all() {
    let Listed {
        mut fixture,
        folder,
        inside: [first, second, third, _],
    } = listed();
    click_with(&mut fixture, first.id, Modifiers::NONE);
    click_with(&mut fixture, second.id, Modifiers::SHIFT);
    fixture.test.take_block_commands();
    fixture.test.take_requests();

    fixture.open_menu(second.id);
    assert!(!fixture.offers("Rename"), "a name is one block's");
    fixture.click_item("Cut");
    let copied = fixture.test.take_copied(formats::BLOCKS);
    let copied = copied[0].decode::<Blocks>().expect("the blocks decode");
    let copied: Vec<_> = copied.blocks.iter().map(|block| block.id).collect();
    assert_eq!(copied, [first.id, second.id]);
    let cut = fixture
        .test
        .take_requests()
        .into_iter()
        .find_map(|call| match call {
            HostCall::CutBlocks { blocks, holder, .. } if !blocks.is_empty() => {
                Some((blocks, holder))
            }
            _ => None,
        });
    assert_eq!(
        cut,
        Some((
            vec![first.id.into_bytes(), second.id.into_bytes()],
            folder.id.into_bytes()
        ))
    );

    fixture.choose(first.id, "Delete");
    let deleted = |block: Uuid| {
        (
            block,
            BlockCommand::Delete {
                block_type: PLAIN.into_bytes(),
                source: BlockParent::Block(folder.id).encode(),
            },
        )
    };
    assert_eq!(
        fixture.test.take_block_commands(),
        [deleted(first.id), deleted(second.id)]
    );

    fixture.choose(third.id, "Delete");
    assert_eq!(
        fixture.test.take_block_commands(),
        [deleted(third.id)],
        "a row that is not selected acts alone"
    );
}
