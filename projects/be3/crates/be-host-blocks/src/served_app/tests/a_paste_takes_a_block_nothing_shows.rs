use super::*;

use be_block_graph::BlockParent;
use be_type_example_counter::CounterContent;

/// Waits until the stack let go of `block`, which nothing shows.
fn let_go(block: Uuid) {
    be_host_stack::wait_until("the stack let go of the block", |_| {
        be_host_stack::node(block).is_none().then_some(())
    });
}

/// The stack lets go of a block nothing shows, as one copied from an editor closed since: a paste
/// or a copy of its content has it read again, and only one that is nowhere is left out.
#[test]
fn a_paste_takes_a_block_nothing_shows() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let (folder, unshown, nowhere) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    for (block, parent) in [
        (folder, BlockParent::Root),
        (unshown, BlockParent::Detached),
    ] {
        be_host_stack::create(
            block,
            CounterContent::CONTENT_TYPE,
            parent,
            Default::default(),
            None,
            false,
        );
    }
    let mut editor = Editor::open(folder, CounterContent::CONTENT_TYPE);
    be_host_stack::flush_and_send();
    let_go(unshown);
    let into = be_sdk_api::BlockParent::Block(folder);
    let copied = editor.ask(|| services::copy_blocks(unshown, into));
    editor.until("the copy is answered", |_| copied.borrow().is_some());
    let copied = copied.take().expect("it was answered");
    let copied = copied
        .expect("the host answers it")
        .expect("the copy is allowed");
    assert_eq!(
        copied.map(|copied| copied.block_type),
        Some(CounterContent::CONTENT_TYPE)
    );

    let_go(unshown);
    let pasted = editor.paste(&[unshown, nowhere], folder, false);
    let pasted: Vec<Uuid> = pasted.iter().map(|pasted| pasted.block_id).collect();
    assert_eq!(pasted, [unshown]);
    be_host_stack::flush_and_send();
    assert!(
        be_host_stack::node(unshown).is_some(),
        "the stack keeps it for the editor, which goes on to place it"
    );
}
