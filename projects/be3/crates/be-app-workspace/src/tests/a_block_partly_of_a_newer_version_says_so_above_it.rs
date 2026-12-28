use super::*;

use be_sdk_beui::{BlockInfo, Unreadable};

#[test]
fn a_block_partly_of_a_newer_version_says_so_above_it() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 600.0)));
    let store = fixture.test.store();
    let mut partly = BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    partly.set_name("Plans");
    partly.unreadable = Some(Unreadable::PartNewer);
    store.add_block(partly.clone());

    show(&mut fixture, opened, None);
    fixture
        .test
        .snapshot("a_block_partly_of_a_newer_version_says_so_above_it");
    assert!(!fixture.test.shown("workspace.unreadable.delete"));
    fixture.test.set_size(Vec2::new(390.0, 800.0));
    fixture.settle();
    fixture
        .test
        .snapshot("a_block_partly_of_a_newer_version_says_so_above_it_on_a_phone");

    partly.unreadable = None;
    store.add_block(partly);
    fixture.settle();
    assert!(!fixture.test.shown("workspace.partly-unread"));
}
