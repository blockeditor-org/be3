use super::*;

use be_sdk_beui::{BlockCommand, BlockInfo, Unreadable};

#[test]
fn a_block_that_cannot_be_read_says_so_above_it_and_can_be_deleted() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 600.0)));
    let store = fixture.test.store();
    let mut unreadable = BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    unreadable.set_name("Plans");
    unreadable.unreadable = Some(Unreadable::Whole);
    store.add_block(unreadable);

    show(&mut fixture, opened, None);
    fixture
        .test
        .snapshot("a_block_that_cannot_be_read_says_so_above_it");
    fixture.test.set_size(Vec2::new(390.0, 800.0));
    fixture.settle();
    fixture
        .test
        .snapshot("a_block_that_cannot_be_read_says_so_above_it_on_a_phone");

    fixture.test.take_block_commands();
    fixture.click_text("Delete");
    assert!(matches!(
        fixture.test.take_block_commands()[..],
        [(block, BlockCommand::Delete { .. })] if block == opened
    ));
}
