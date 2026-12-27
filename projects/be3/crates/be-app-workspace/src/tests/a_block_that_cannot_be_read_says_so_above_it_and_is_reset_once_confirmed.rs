use super::*;

use be_sdk_beui::{BlockCommand, BlockInfo};

#[test]
fn a_block_that_cannot_be_read_says_so_above_it_and_is_reset_once_confirmed() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1100.0, 600.0)));
    let store = fixture.test.store();
    let mut unreadable = BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    unreadable.set_name("Plans");
    unreadable.unreadable = true;
    store.add_block(unreadable);

    show(&mut fixture, opened, None);
    fixture
        .test
        .snapshot("a_block_that_cannot_be_read_says_so_above_it");

    fixture.test.take_block_commands();
    fixture.click_text("Reset…");
    fixture
        .test
        .snapshot("resetting_a_block_that_cannot_be_read_asks_first");
    assert_eq!(fixture.test.take_block_commands(), []);
    let confirm = {
        let document = fixture.test.document();
        let root = document.root().expect("a root is mounted");
        let reset = find_text(&document, root, "Reset", Match::Exact).expect("it can be confirmed");
        document.node_rect(reset).expect("it is laid out").center()
    };
    fixture.test.click(confirm);
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        [(opened, BlockCommand::Reset)]
    );

    fixture.click_text("Delete");
    assert!(matches!(
        fixture.test.take_block_commands()[..],
        [(block, BlockCommand::Delete { .. })] if block == opened
    ));
}
