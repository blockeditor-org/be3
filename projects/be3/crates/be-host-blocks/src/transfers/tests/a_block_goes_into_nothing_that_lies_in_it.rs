use super::*;

/// Nothing at the root would hold either. Of two moves asked for together, each into the other's
/// block, the one that comes second to its parent is refused, whichever that is.
#[test]
fn a_block_goes_into_nothing_that_lies_in_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [one, other] = [folder("One"), folder("Other")];
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let kind = FolderContent::CONTENT_TYPE;
    let root = SidebarDragSource::Root;

    transfers.queue_move(&mut host, Change::own(), one, kind, root, other, false);
    transfers.queue_move(&mut host, Change::own(), other, kind, root, one, false);
    step_until(&mut transfers, &mut host, "made one", str::is_empty);
    let parent = |block| be_host_stack::node(block).and_then(|node| node.parent);
    let (outer, inner, refusal) = match parent(one) == Some(BlockParent::Root) {
        true => (one, other, "Other can't hold One"),
        false => (other, one, "One can't hold Other"),
    };
    assert!(refused(refusal));
    assert_eq!(parent(inner), Some(BlockParent::Block(outer)));
    assert_eq!(parent(outer), Some(BlockParent::Root));
    wait_listed(outer, inner, true);
    wait_listed(inner, outer, false);

    transfers.queue_move(&mut host, Change::own(), outer, kind, root, inner, false);
    assert!(transfers.is_empty(), "refused as it is asked for");
}
