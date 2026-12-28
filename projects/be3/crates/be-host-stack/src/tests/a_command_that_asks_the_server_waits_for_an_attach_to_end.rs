use super::*;

/// Asked while the device is signed in and attaches, what only the server can answer waits for
/// that rather than being refused as offline: it is answered once the device is online, or
/// refused when the attach fails. An edit made meanwhile does not wait.
#[test]
fn a_command_that_asks_the_server_waits_for_an_attach_to_end() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    for (reached, count) in [(true, 3), (false, 5)] {
        harness.reconnect_unanswered();
        let (listed, answered) = std::sync::mpsc::channel();
        list_members(Box::new(move |members| {
            let _ = listed.send(members.is_ok());
        }));
        add(block, 2);
        wait_for_count(block, count);
        assert!(
            answered.try_recv().is_err(),
            "the command behind it is carried out, and this one waits"
        );
        match reached {
            true => harness.relay().hold_requests(false),
            false => harness.relay().offline(true),
        }
        assert_eq!(answered.recv(), Ok(reached));
    }
}
