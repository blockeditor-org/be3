use be_type_workspace::FolderContent;

use super::*;

/// Unlink's copy is named by its container once it is kept. A local account's goes on as its stack
/// stops, as no server is lost: nobody is left to name it, so none is kept there.
#[test]
fn a_copy_the_stack_stops_amid_leaves_nothing_nobody_names() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(harness.directory.join("local"))
    };
    start(local());
    let [copied, container] = [(); 2].map(|()| Uuid::new_v4());
    make(copied, CounterContent::CONTENT_TYPE);
    make(container, FolderContent::CONTENT_TYPE);
    open(copied, CounterContent::CONTENT_TYPE);
    add(copied, 1);
    wait_for_count(copied, 1);
    flush();

    wait_on_a_hung_module(copied);
    let copying = files::copy_alone(copied, container);
    assert_eq!(copying.answer(), None);
    stop_now();
    crate::types::hang(false);
    platform::wait_for_stopped();

    start(local());
    flush();
    // Asked of the store, as no list shows a block its container does not name.
    let peer = crate::wait_until("has its peer", |shared| shared.peer.clone());
    let under = peer.children(be_block_graph::BlockParent::Block(container));
    let under = runtime().block_on(under).expect("it lists them");
    assert_eq!(under.len(), 0);
}
