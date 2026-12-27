use super::*;

use be_block_content::LOCAL_ID;
use be_type_example_counter::CounterContent;

/// Only a checkout says which block of its repository a copy is.
#[test]
fn an_app_neither_gives_a_block_a_local_id_nor_takes_its_own() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let made = Uuid::now_v7();
    let mut editor = Editor::open(Uuid::new_v4(), CounterContent::CONTENT_TYPE);
    let mut claimed = be_block_content::BlockMetadata::default();
    claimed.insert(&LOCAL_ID, &Uuid::from_u128(5));

    let asked = editor.create(
        made,
        BlockLocation::Root,
        be_host_stack::app_graph::wire_entries(&claimed.defined),
    );
    assert_eq!(asked, Some(Ok(())));
    for value in [claimed.defined.get(&LOCAL_ID.id).cloned(), None] {
        assert!(editor.denied(|| blocks::act(
            made.into_bytes(),
            be_sdk_api::BlockCommand::Define {
                change: None,
                key: LOCAL_ID.id.into_bytes(),
                value,
            },
        )));
    }
    be_host_stack::flush_and_send();
    let node = be_host_stack::node(made).expect("the block was made");
    assert_eq!(node.metadata.get(&LOCAL_ID), None);
}
