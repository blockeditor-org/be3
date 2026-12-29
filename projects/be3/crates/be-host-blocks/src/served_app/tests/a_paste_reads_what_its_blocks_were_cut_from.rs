use super::*;

use be_block_graph::BlockParent;
use be_type_database::database_view::{DatabaseView, DatabaseViewContent};
use be_type_example_counter::CounterContent;

/// A reference is cut from a block whose editor closes before the paste, so the stack lets go of
/// both: the paste has them read again, and still names where the reference was cut from.
#[test]
fn a_paste_reads_what_its_blocks_were_cut_from() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(DatabaseViewContent::CONTENT_TYPE);
    knows(CounterContent::CONTENT_TYPE);
    let (folder, holder, linked) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let content = DatabaseViewContent::new(&DatabaseView::of(linked)).written();
    for (block, content_type, parent, content) in [
        (
            folder,
            CounterContent::CONTENT_TYPE,
            BlockParent::Root,
            None,
        ),
        (
            linked,
            CounterContent::CONTENT_TYPE,
            BlockParent::Root,
            None,
        ),
        (
            holder,
            DatabaseViewContent::CONTENT_TYPE,
            BlockParent::Root,
            Some(content),
        ),
    ] {
        be_host_stack::create(
            block,
            content_type,
            parent,
            Default::default(),
            content,
            false,
        );
    }
    let mut cutter = Editor::open(holder, DatabaseViewContent::CONTENT_TYPE);
    be_host_stack::flush_and_send();
    be_host_stack::wait_until("the holder may be changed", |_| {
        be_host_stack::access(holder).can_edit().then_some(())
    });
    let cut = cutter.ask(|| services::cut_blocks(vec![linked], holder));
    assert_eq!(cut.take(), Some(Ok(())));
    cutter.close();
    let mut paster = Editor::open(folder, CounterContent::CONTENT_TYPE);
    // Which keeps those at the root.
    be_host_stack::want(be_host_stack::Owner::Host, Vec::new());
    be_host_stack::flush_and_send();
    be_host_stack::wait_until("the stack let go of both", |_| {
        let gone = |block| be_host_stack::node(block).is_none();
        (gone(holder) && gone(linked)).then_some(())
    });
    let pasted = paster.paste(&[linked], folder, false);
    let from: Vec<_> = pasted.iter().map(|pasted| pasted.cut_from).collect();
    assert_eq!(from, [Some(holder)]);
}
