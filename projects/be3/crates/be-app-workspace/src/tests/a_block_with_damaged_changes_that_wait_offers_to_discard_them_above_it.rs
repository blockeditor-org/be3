use super::*;

use be_sdk_beui::{BlockCommand, BlockInfo, Unreadable};

/// A block that does not open only for damaged changes this device had yet to send is not to be
/// deleted for it: it offers to discard those, which it asks about first.
#[test]
fn a_block_with_damaged_changes_that_wait_offers_to_discard_them_above_it() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 600.0)));
    let store = fixture.test.store();
    let mut damaged = BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    damaged.set_name("Plans");
    damaged.unreadable = Some(Unreadable::Unsent);
    store.add_block(damaged.clone());

    show(&mut fixture, opened, None);
    fixture
        .test
        .snapshot("a_block_with_damaged_changes_says_so_above_it");
    fixture.test.set_size(Vec2::new(390.0, 800.0));
    fixture.settle();
    fixture
        .test
        .snapshot("a_block_with_damaged_changes_says_so_above_it_on_a_phone");
    assert!(!fixture.test.shown("workspace.unreadable.delete"));

    fixture.test.take_block_commands();
    fixture.test.click("workspace.unreadable.discard");
    fixture.settle();
    fixture
        .test
        .snapshot("asking_to_discard_the_damaged_changes_of_a_block");
    fixture.test.click("workspace.discard-unsent.cancel");
    fixture.settle();
    assert!(fixture.test.take_block_commands().is_empty());

    fixture.test.click("workspace.unreadable.discard");
    fixture.settle();
    fixture.test.click("workspace.discard-unsent.confirm");
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        [(opened, BlockCommand::DiscardUnsent)]
    );

    damaged.unreadable = None;
    store.add_block(damaged);
    fixture.settle();
    assert!(!fixture.test.shown("workspace.damaged-unsent"));
}
