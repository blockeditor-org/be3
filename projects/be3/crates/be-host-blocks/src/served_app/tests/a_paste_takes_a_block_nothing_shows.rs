use super::*;

use be_block_graph::BlockParent;
use be_type_example_counter::CounterContent;

/// The stack lets go of a block nothing shows, as one copied from an editor closed since: a paste
/// has it read again, and leaves out only one that is nowhere.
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
    be_host_stack::wait_until("the stack let go of the block nothing shows", |_| {
        let known = |block| be_host_stack::node(block).is_some();
        (known(folder) && !known(unshown)).then_some(())
    });

    let pasted = editor.paste(&[unshown, nowhere], folder, false);
    let pasted: Vec<Uuid> = pasted.iter().map(|pasted| pasted.block_id).collect();
    assert_eq!(pasted, [unshown]);
}
