use super::*;

use be_block_content::LiveEdit;
use be_sdk_api::{Failure, StoredHead};
use be_type_example_counter::{Counter, CounterContent};

fn saved_head(block: Uuid, after: Option<be_block_commit::CommitId>) -> be_block_commit::CommitId {
    be_host_stack::wait_until("saved a new head", |shared| {
        shared
            .graph
            .get(block)
            .and_then(|node| node.head)
            .filter(|head| Some(*head) != after)
    })
}

fn heads(told: &[BlockValue]) -> Vec<Result<Option<StoredHead>, Failure>> {
    told.iter()
        .map(|value| match value {
            BlockValue::Head(head) => head.clone(),
            other => panic!("not a head: {other:?}"),
        })
        .collect()
}

fn stored(head: &Result<Option<StoredHead>, Failure>) -> (i64, [u8; 32]) {
    let head = head.as_ref().ok().and_then(Option::as_ref).expect("a head");
    assert_eq!(head.content_type, CounterContent::CONTENT_TYPE.into_bytes());
    let counter = CounterContent::decode(&head.bytes).expect("the stored bytes are a counter");
    (counter.root().value(), head.commit)
}

fn add(block: Uuid, by: i64) {
    be_host_stack::operate(block, CounterContent::encode_operation(&Counter::add(by)));
    be_host_stack::flush_and_send();
}

/// An editor watching a block's head is told the bytes stored at it, and again once a new head
/// is saved, and nothing between.
#[test]
fn an_editor_watching_a_blocks_head_is_sent_its_stored_bytes() {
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
    be_host_stack::open(block, CounterContent::CONTENT_TYPE);
    add(block, 4);
    let first = saved_head(block, None);
    let mut editor = Editor::open(Uuid::nil(), Uuid::nil());
    let told = editor.watch(BlockSubject::Head(block.into_bytes()));
    editor.until("the head", |_| !told.borrow().is_empty());
    let sent = heads(&told.take());
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(stored(&sent[0]), (4, *first.hash().as_bytes()));
    editor.step();
    assert!(told.borrow().is_empty(), "nothing was saved since");

    add(block, 1);
    let second = saved_head(block, Some(first));
    editor.until("the new head", |_| !told.borrow().is_empty());
    let sent = heads(&told.take());
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(stored(&sent[0]), (5, *second.hash().as_bytes()));
}
