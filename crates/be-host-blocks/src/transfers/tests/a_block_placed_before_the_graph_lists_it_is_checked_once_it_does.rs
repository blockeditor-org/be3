use super::*;

/// A host that knows each block's type as a command names it, else as the graph lists it.
#[derive(Default)]
struct Typed(std::collections::HashMap<Uuid, Uuid>);

impl TransferHost for Typed {
    fn block_type_of(&self, block: Uuid) -> Option<Uuid> {
        self.0
            .get(&block)
            .copied()
            .or_else(|| be_host_stack::node(block).map(|node| node.content_type))
    }

    fn remember_type(&mut self, block: Uuid, block_type: Uuid) {
        self.0.insert(block, block_type);
    }

    fn show_copy(&mut self, _: Uuid, _: Uuid, _: Uuid) {
        panic!("a placement shows no copy")
    }
}

/// An editor places a block it just made (a creation it committed) before the stack has made
/// it, so the account's access to the block cannot be read yet: the placement waits for the
/// graph to list the block, then is refused if the account may not edit it, before the
/// container is asked anything.
#[test]
fn a_block_placed_before_the_graph_lists_it_is_checked_once_it_does() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    let made = Uuid::new_v4();
    let mut transfers = Transfers::default();
    let mut host = Typed::default();

    transfers.queue_placement(&mut host, made, Uuid::from_u128(0xa), folder, false);
    transfers.step(&mut host);
    assert!(!transfers.is_empty(), "the placement waits for the block");
    assert!(be_host_base::notices::shown().is_empty(), "nothing is refused yet");

    be_host_stack::simulate_access(made, Some(Access::View));
    be_host_stack::create(
        made,
        Uuid::from_u128(0xa),
        BlockParent::Detached,
        be_block_content::BlockMetadata::named("Just made"),
        None,
        false,
    );
    transfers.step(&mut host);
    assert!(refused("Just made can't be moved: you can't edit it."));
    assert!(transfers.is_empty(), "the refused placement is dropped");
    be_host_stack::forget_simulated_access();
}
