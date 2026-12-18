use super::*;

/// A stack whose server is out of reach as it starts waits to connect again on a clock no one
/// moves: its worker, still in its first connect, has no replica open to seal and takes no
/// command. A flush then answers at once rather than waiting for a worker that would answer only
/// once it connected (be-host-runtime's `an_instance_that_stops_keeps_no_opening_waiting` hung so
/// in its harness's drop), and the stack stops, ending its first connect.
#[test]
fn a_flush_before_the_first_connect_answers_at_once_and_the_stack_stops() {
    let mut harness = Harness::start().on_manual_clock();
    harness.stop_server();
    harness.connect();
    wait_until(
        "its first connect failed and waits to try again",
        |shared| shared.reconnect.is_some(),
    );
    assert_eq!(crate::flush(), 0, "nothing was unsaved");
    crate::stop_and_wait();
    harness.start_server();
}
