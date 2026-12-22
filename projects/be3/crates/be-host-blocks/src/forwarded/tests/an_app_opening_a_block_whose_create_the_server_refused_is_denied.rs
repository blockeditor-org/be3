use super::*;

use be_sdk_api::{AccessLevel, Failure};
use be_type_example_counter::CounterContent;

/// An app names, as its new block's id, a block the server holds that this device has never
/// listed (made from another device, under a folder not opened here): the host makes it here, the
/// server refuses the create, and the opening the app asked for meanwhile is answered refused by
/// the host, never sent, and never left waiting.
#[test]
fn an_app_opening_a_block_whose_create_the_server_refused_is_denied() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let taken = harness.block_out_of_sight(CounterContent::CONTENT_TYPE);
    assert!(
        be_host_stack::node(taken).is_none(),
        "this device lists the block"
    );
    let mut editor = Editor::open(Uuid::new_v4(), CounterContent::CONTENT_TYPE);
    assert_eq!(
        editor.create(taken, BlockLocation::Root, Vec::new()),
        Some(Ok(()))
    );
    let opened = editor.ask(|| {
        services::set_access(
            taken.into_bytes(),
            be_block_graph::ANYONE_INSIDE.into_bytes(),
            AccessLevel::View,
        )
    });
    editor.until("the opening's answer", |_| opened.borrow().is_some());
    assert_eq!(opened.take(), Some(Ok(Err(Failure::Denied))));
}
