use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockParent, DropAction};
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_block_carried_in_from_elsewhere_drops_among_the_rows_in_that_place() {
    let projects = named_block(2, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let folder = projects.id;
    let first = named_block(5, PLAIN, folder, "First");
    let second = named_block(6, PLAIN, folder, "Second");
    let mut fixture = page(projects, vec![first.clone(), second.clone()]);
    containers_hold_blocks(&mut fixture);
    fixture.settle();
    fixture.asked();
    let carried = Uuid::from_u128(9);
    let place = |block: Uuid, linked: bool| {
        (
            block,
            BlockCommand::Place {
                change: Uuid::nil(),
                block_type: PLAIN,
                parent: BlockParent::Block(folder),
                linked,
            },
        )
    };
    let reorder = |block: Uuid, from: Uuid, after: Option<Uuid>| {
        (
            block,
            BlockCommand::Reorder {
                change: Uuid::nil(),
                from: Some(from),
                parent: folder,
                after,
            },
        )
    };

    let above_second = across(fixture.row(second.id), 0.2);
    assert!(fixture.arrive(carried, above_second));
    for _ in 0..30 {
        fixture.test.advance(std::time::Duration::from_millis(16));
        fixture.test.run();
    }
    fixture
        .test
        .snapshot("a_block_carried_in_from_elsewhere_over_the_rows");
    fixture.test.drag_block(above_second, carried, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        vec![
            place(carried, false),
            reorder(carried, second.id, Some(first.id))
        ],
        "it is placed in the page's folder, then takes the place between First and Second"
    );

    let page = fixture.row(second.id).center() + Vec2::new(0.0, 140.0);
    fixture
        .test
        .drag_block_as(page, carried, PLAIN, true, DropAction::Reference);
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        vec![
            place(carried, true),
            reorder(carried, second.id, Some(second.id))
        ],
        "on the page itself, it is linked from there after them all"
    );

    let above_first = across(fixture.row(first.id), 0.2);
    fixture.test.drag_block(above_first, second.id, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        vec![reorder(second.id, first.id, None)],
        "one the page lists, carried in from another page of it, only takes another place"
    );
}
