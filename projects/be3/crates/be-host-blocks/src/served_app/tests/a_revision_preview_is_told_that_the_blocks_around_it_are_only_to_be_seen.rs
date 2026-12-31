use super::*;

use be_sdk_api::{AccessLevel, BlockQuery};
use be_type_example_counter::CounterContent;

/// An editor of a block is told that its account may edit another; one of a revision preview of the
/// first, or of a block nested in that, that it may only see it. So what a preview shows of the
/// blocks around it (a row's page, a table under a view) offers no edit, which would be refused.
#[test]
fn a_revision_preview_is_told_that_the_blocks_around_it_are_only_to_be_seen() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let counter = CounterContent::CONTENT_TYPE;
    let (block, head) = saved_counter();
    let (beside, _) = saved_counter();
    let mut holder = Editor::open(block, counter);
    let held = holder.preview(block, head);
    let preview = holder.previewed(&held);
    let nested = be_host_stack::revisions::alias(preview, beside);

    let access = |told: &BlockValue| match told {
        BlockValue::Blocks(Ok(blocks)) => blocks.first().map(|block| block.access),
        _ => None,
    };
    let told = |editor: &mut Editor| {
        let told = editor.watch(BlockSubject::Blocks(BlockQuery::Block(beside)));
        editor.until("the editor is told of the block beside it", |_| {
            told.borrow().iter().any(|told| access(told).is_some())
        });
        told.borrow().iter().find_map(access).expect("just checked")
    };
    assert!(told(&mut holder).can_edit());
    for shown in [preview, nested] {
        let mut editor = Editor::open(shown, counter);
        assert_eq!(told(&mut editor), AccessLevel::View);
        editor.close();
    }
    holder.let_go(held);
}
