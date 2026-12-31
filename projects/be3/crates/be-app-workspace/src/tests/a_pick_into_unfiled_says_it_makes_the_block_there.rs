use be_sdk_beui::BlockParent;

use super::*;

#[test]
fn a_pick_into_unfiled_says_it_makes_the_block_there() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let making = making_in(BlockParent::Unfiled);
    let mut fixture = picking(&fixture, making, BlockParent::Unfiled);
    fixture.settle();
    fixture.test.settle();

    assert!(
        fixture.says("New in Unfiled"),
        "the list says where the new block goes"
    );
    fixture
        .test
        .snapshot("a_pick_into_unfiled_says_it_makes_the_block_there");
}
