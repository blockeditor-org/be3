use futures_util::FutureExt;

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
        let mut listed = std::pin::pin!(list_members());
        add(block, 2);
        wait_for_count(block, count);
        assert!(
            (&mut listed).now_or_never().is_none(),
            "the command behind it is carried out, and this one waits"
        );
        match reached {
            true => harness.relay().hold_requests(false),
            false => harness.relay().offline(true),
        }
        assert_eq!(runtime().block_on(listed).is_ok(), reached);
    }
}
