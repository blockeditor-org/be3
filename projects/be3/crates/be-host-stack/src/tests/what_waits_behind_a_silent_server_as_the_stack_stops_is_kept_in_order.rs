use be_block_graph::BlockParent;
use be_type_workspace::FolderContent;

use super::*;

/// What a person did to blocks a command on a silent server holds waits behind that command. The
/// stack stops meanwhile, as another account or organization is chosen: the next one, on the same
/// device, has all of it, in the order it was done.
#[test]
fn what_waits_behind_a_silent_server_as_the_stack_stops_is_kept_in_order() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [counter, folder, made, moved] = std::array::from_fn(|_| Uuid::new_v4());
    for block in [counter, moved] {
        make(block, CounterContent::CONTENT_TYPE);
    }
    make(folder, FolderContent::CONTENT_TYPE);
    open(counter, CounterContent::CONTENT_TYPE);
    add(counter, 1);
    wait_for_count(counter, 1);
    ask_for(vec![Query::Block(moved), Query::Block(folder)]);
    wait_until("knows the blocks", |shared| {
        [moved, folder]
            .iter()
            .all(|block| shared.graph.get(*block).is_some())
    });
    flush_and_send();

    harness.relay().stall();
    for block in [counter, folder] {
        list_access(block, |_| {});
    }
    wait_until("the lane holds both", |shared| shared.serving == 2);
    add(counter, 2);
    set_name(counter, Some("First".to_owned()));
    create(
        made,
        CounterContent::CONTENT_TYPE,
        BlockParent::Block(folder),
        be_block_content::BlockMetadata::named("Made"),
        None,
        false,
    );
    set_parent(moved, BlockParent::Block(folder));
    set_name(counter, Some("Second".to_owned()));
    // At once: a flush first gives the server a while.
    stop_now();
    platform::wait_for_stopped();

    harness.connect();
    open(counter, CounterContent::CONTENT_TYPE);
    wait_for_count(counter, 3);
    ask_for([counter, made, moved].map(Query::Block).to_vec());
    wait_until("shows what was done", |shared| {
        let named = |block, name: &str| {
            let node = shared.graph.get(block);
            node.and_then(|node| node.metadata.name()).as_deref() == Some(name)
        };
        let inside = |block| {
            let node = shared.graph.get(block);
            node.is_some_and(|node| node.parent == Some(BlockParent::Block(folder)))
        };
        named(counter, "Second") && named(made, "Made") && inside(made) && inside(moved)
    });
}
