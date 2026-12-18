use super::*;

/// A stack whose server is out of reach as it starts waits to connect again on a driven clock
/// no one else moves, its worker still in its first connect, taking no command. A flush moves
/// the clock on to each try, as `wait_until` would, until its own patience on that clock runs
/// out, rather than waiting for good for a worker that answers only once it connected
/// (be-host-runtime's `an_instance_that_stops_keeps_no_opening_waiting` hung so in its
/// harness's drop); and the stack stops, ending its first connect.
#[test]
fn a_flush_while_the_first_connect_waits_on_a_driven_clock_gives_up_and_the_stack_stops() {
    let mut harness = Harness::start().on_driven_clock();
    harness.stop_server();
    harness.connect();
    wait_until("its first connect failed and waits to try again", |shared| {
        shared.reconnect.is_some()
    });
    assert_eq!(crate::flush(), 0, "nothing was unsaved");
    crate::stop_and_wait();
    harness.start_server();
}
