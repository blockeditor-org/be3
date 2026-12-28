use super::*;

use std::sync::atomic::Ordering;

#[test]
fn a_block_left_unsealed_that_does_not_open_holds_up_no_other_and_is_sealed_at_a_later_start() {
    let harness = Harness::start();
    harness.connect();
    // The blocks open from the last of their ids: the counter first.
    let (note, counter) = (Uuid::from_u128(1), Uuid::from_u128(2));
    make(counter, CounterContent::CONTENT_TYPE);
    make(note, be_type_text::TextContent::CONTENT_TYPE);
    open(counter, CounterContent::CONTENT_TYPE);
    open(note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened both", |shared| {
        shared.blocks.contains_key(&counter) && shared.blocks.contains_key(&note)
    });
    flush_and_send();
    add(counter, 5);
    wait_for_count(counter, 5);
    type_text(note, 0, "typed");
    wait_until("typed into the note", |shared| {
        text_of(shared, note).as_deref() == Some("typed")
    });
    kill();

    crate::types::WITHOUT_COUNTER.store(true, Ordering::SeqCst);
    harness.connect();
    sealed_and_sent(note);
    let sent = |expected: Option<i64>| {
        let other = Device::online(&harness);
        assert_eq!(other.read(note), "typed");
        let peer = std::sync::Arc::clone(&other.peer.borrow());
        let read = other.runtime.block_on(peer.open::<CounterContent>(counter));
        let read = read.expect("the counter opens");
        assert_eq!(read.map(|read| read.root().value()), expected);
    };
    sent(None);
    stop();

    crate::types::WITHOUT_COUNTER.store(false, Ordering::SeqCst);
    harness.connect();
    sealed_and_sent(counter);
    stop();
    sent(Some(5));
}

fn sealed_and_sent(block: Uuid) {
    ask_for(vec![Query::Block(block)]);
    wait_until("sealed the block and sent it", |shared| {
        let head = shared.graph.get(block).and_then(|node| node.head);
        shared.connected && head.is_some() && shared.waiting == 0 && !shared.draining
    });
}
