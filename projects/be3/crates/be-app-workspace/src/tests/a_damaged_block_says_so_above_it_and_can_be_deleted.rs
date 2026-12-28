use super::*;

use be_sdk_beui::{BlockCommand, BlockInfo, Unreadable};

#[test]
fn a_damaged_block_says_so_above_it_and_can_be_deleted() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 600.0)));
    let store = fixture.test.store();
    let mut damaged = BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    damaged.set_name("Plans");
    damaged.unreadable = Some(Unreadable::Damaged);
    store.add_block(damaged.clone());

    show(&mut fixture, opened, None);
    fixture.test.snapshot("a_damaged_block_says_so_above_it");
    fixture.test.set_size(Vec2::new(390.0, 800.0));
    fixture.settle();
    fixture
        .test
        .snapshot("a_damaged_block_says_so_above_it_on_a_phone");

    fixture.test.take_block_commands();
    fixture.click_text("Delete");
    assert!(matches!(
        fixture.test.take_block_commands()[..],
        [(block, BlockCommand::Delete { .. })] if block == opened
    ));

    // One gone for good says so in its place.
    damaged.unreadable = Some(Unreadable::Gone);
    store.add_block(damaged);
    fixture.settle();
    assert!(fixture.test.shown("workspace.gone"));
    assert!(fixture.test.shown("workspace.unreadable.delete"));
    assert!(!fixture.test.shown("workspace.damaged"));
}
