use super::*;

/// While the device first connects, that is what a block it holds nothing of waits for: its editor
/// goes on loading, and only a connection that failed has it told that the block is not here.
#[test]
fn a_block_not_on_this_device_loads_until_the_first_connect_ends() {
    use be_block_graph::BlockParent;
    let harness = Harness::relayed().on_manual_clock();
    let other = Device::past_the_relay(&harness);
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    let (elsewhere, here) = (Uuid::new_v4(), Uuid::new_v4());
    other.runtime.block_on(async {
        peer.create_with_id::<CounterContent>(elsewhere, BlockParent::Root)
            .await
            .expect("the other device makes a counter");
        peer.save(elsewhere, &CounterContent::default(), None)
            .await
            .expect("the other device publishes it");
    });
    harness.connect();
    make(here, CounterContent::CONTENT_TYPE);
    flush_and_send();
    ask_for(vec![Query::Block(elsewhere)]);
    wait_until("listed the other device's counter", |shared| {
        (shared.graph.get(elsewhere)).is_some_and(|node| node.head.is_some())
    });
    let told = |editor: &mut Editor<CounterContent>| {
        (editor.take_received().into_iter()).find_map(|message| match message {
            be_sdk_type_guest::editor::ToEditor::Failed(why) => Some(why),
            _ => None,
        })
    };
    // Starts with a connection that is not answered yet, and asks for the counter.
    let starts = || {
        stop();
        let mut attaching = harness.relay().count(attaches);
        harness
            .relay()
            .hold_requests_at(std::sync::Arc::new(attaches));
        harness.connect();
        let mut editor = Editor::<CounterContent>::attach(elsewhere);
        open(here, CounterContent::CONTENT_TYPE);
        wait_until("opened what is here, asked for after it", |shared| {
            shared.blocks.contains_key(&here)
        });
        // Let go before it is held, it would be held for good.
        runtime()
            .block_on(attaching.wait_for(|asked| *asked > 0))
            .expect("the device asks the server as it attaches");
        assert!(status().connecting);
        assert!(!out_of_reach(elsewhere));
        assert_eq!(told(&mut editor), None);
        editor
    };

    let mut editor = starts();
    harness.relay().offline(true);
    let mut why = None;
    while why.is_none() {
        crate::wait_for_frames("told the block is not here", editor.id);
        why = told(&mut editor);
    }
    assert_eq!(why.as_deref(), Some(be_block_content::NOT_HERE_YET));
    wait_until("said the block is out of reach", |shared| {
        shared.out_of_reach.contains(&elsewhere)
    });
    drop(editor);
    harness.relay().offline(false);

    let mut editor = starts();
    harness.relay().hold_requests(false);
    let mut said = None;
    while editor.mirror.content().is_none() {
        crate::wait_for_frames("was sent the counter", editor.id);
        said = said.or(told(&mut editor));
    }
    assert_eq!(said, None);
}
