use super::*;

/// A share needs the server's answer, which a stack that stops waits for no more, and nobody is
/// left to hear the reply: a notice says so, whether it was asked of the server or had yet to be.
#[test]
fn a_share_left_unanswered_as_the_stack_stops_is_told() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    flush_and_send();
    let share = || {
        drop(set_access(
            block,
            Uuid::new_v4(),
            be_block_graph::Access::View,
        ))
    };
    let told = || -> Vec<String> {
        let shown = be_host_base::notices::shown();
        let messages = shown.into_iter().map(|notice| notice.message);
        messages
            .filter(|message| message.starts_with("Sharing"))
            .collect()
    };

    harness.relay().stall();
    share();
    wait_until("asks the server", |shared| {
        shared.serving == 1 && shared.starting.load(std::sync::atomic::Ordering::Acquire) == 0
    });
    stop_now();
    platform::wait_for_stopped();
    assert_eq!(
        told(),
        ["Sharing may not have been changed: the server did not answer in time."]
    );
    be_host_base::notices::clear();

    harness.connect();
    harness.reconnect_unanswered();
    share();
    wait_until("waits for the attach", |shared| shared.held_for_server == 1);
    stop_now();
    platform::wait_for_stopped();
    assert_eq!(
        told(),
        ["Sharing was not changed: the server did not answer in time."]
    );
    be_host_base::notices::clear();
}
