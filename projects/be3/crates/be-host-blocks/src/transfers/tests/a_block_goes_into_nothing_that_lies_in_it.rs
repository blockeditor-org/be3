use super::*;

/// Nothing at the root would hold either. The second of two moves asked for together would do it
/// too, once the first is made.
#[test]
fn a_block_goes_into_nothing_that_lies_in_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [outer, inner] = [folder("Outer"), folder("Inner")];
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let kind = FolderContent::CONTENT_TYPE;
    let root = SidebarDragSource::Root;

    transfers.queue_move(&mut host, inner, kind, root, outer, false);
    transfers.queue_move(&mut host, outer, kind, root, inner, false);
    step_until(&mut transfers, &mut host, "made one", str::is_empty);
    assert!(refused("Inner can't hold Outer"));
    let parent = |block| be_host_stack::node(block).and_then(|node| node.parent);
    assert_eq!(parent(inner), Some(BlockParent::Block(outer)));
    assert_eq!(parent(outer), Some(BlockParent::Root));
    wait_listed(inner, outer, false);

    transfers.queue_move(&mut host, outer, kind, root, inner, false);
    assert!(transfers.is_empty(), "refused as it is asked for");
}
