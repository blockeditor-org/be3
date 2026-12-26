use super::*;

use be_type_example_counter::CounterContent;

/// An editor watching its block's members is told them, each named: here the block's only
/// member is its author, this account, named by the name this device holds of it, the one on
/// the card it hands out.
#[test]
fn an_editor_watching_its_blocks_members_is_told_their_names() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    be_host_stack::flush_and_send();
    let mut editor = Editor::open(block, CounterContent::CONTENT_TYPE);
    let told = editor.watch(BlockSubject::Members);
    editor.until("the members the server named", |_| {
        !told.borrow().is_empty()
    });
    let named = match told.take().pop() {
        Some(BlockValue::Members(members)) => members.expect("the server named the members"),
        other => panic!("not members: {other:?}"),
    };
    let me = be_host_stack::account().expect("signed in");
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].account, me.into_bytes());
    assert!(named[0].verified);
    assert_eq!(named[0].name, "Counter");
}
