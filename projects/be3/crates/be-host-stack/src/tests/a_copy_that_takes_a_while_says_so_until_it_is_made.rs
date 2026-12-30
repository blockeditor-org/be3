use super::*;

use be_block_graph::BlockParent;
use be_type_workspace::FolderContent;

/// A copy whose tree a silent server is yet to list is told to the person, until it is made, and
/// keeps no edit from the device's storage meanwhile. It lies in the block it is copied into from
/// the start.
#[test]
fn a_copy_that_takes_a_while_says_so_until_it_is_made() {
    let harness = Harness::relayed().on_clock(be_block_client::Clock::real());
    harness.connect();
    let [folder, other] = ["Trip", "Other"].map(|name| {
        let block = Uuid::now_v7();
        create(
            block,
            FolderContent::CONTENT_TYPE,
            BlockParent::Root,
            be_block_content::BlockMetadata::named(name),
            None,
            false,
        );
        block
    });
    flush_and_send();

    harness.relay().hold_requests(true);
    let copying = crate::copy_alone(folder, other);
    assert_eq!(notices_about("Copying"), Vec::<String>::new());
    // The worker waits for the server, so only the page's updates say that it told.
    let told = loop {
        crate::take_updates();
        if let Some(told) = notices_about("Copying").pop() {
            break told;
        }
        assert_eq!(copying.answer(), None, "it waits for the server");
        std::thread::yield_now();
    };
    assert_eq!(told, "Copying “Trip”…");
    flush();
    assert_eq!(copying.answer(), None, "it still waits for the server");
    harness.relay().hold_requests(false);
    let copied = crate::wait_until("copied the folder", |_| copying.answer());
    let (copy, _) = copied.expect("it is copied");
    let parent = node(copy).and_then(|node| node.parent);
    assert_eq!(parent, Some(BlockParent::Block(other)));
    assert_eq!(notices_about("Copying"), Vec::<String>::new());
}
