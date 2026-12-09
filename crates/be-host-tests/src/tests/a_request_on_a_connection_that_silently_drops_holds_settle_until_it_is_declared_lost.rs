use super::*;

/// A request sent on a connection that has silently stopped carrying anything keeps the host
/// busy, naming it, only until the connection is declared lost (its ping unanswered, about 25 s
/// on): then the host settles, and once the network is back the request is answered.
#[test]
fn a_request_on_a_connection_that_silently_drops_holds_settle_until_it_is_declared_lost() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.click("Tab \"Settings\"");
    host.wait("#settings.storage");
    host.synced();

    host.unreachable();
    host.run(&["--no-settle", "click", "#settings.storage"]);
    // The page opens its editor on a timer, which the stopped clock moves past; its watch then
    // asks the server.
    let held = host.within(std::time::Duration::from_secs(3), &["pause", "100"]);
    let Err(held) = held else {
        panic!("the host settled while its request to the server went unanswered");
    };
    assert!(
        held.contains("the block store awaits the server's answer to"),
        "the host is busy naming the request: {held}"
    );
    // Its ping goes unanswered on the frame clock, which the stack's instance keeps time by and
    // a stopped clock's pause moves only once the host is quiet, so the clock runs for it.
    host.run(&["--no-settle", "clock", "run"]);
    let settled = host.within(std::time::Duration::from_secs(60), &["settle"]);
    assert!(
        settled.is_ok(),
        "the host settles once the connection is declared lost: {:?}",
        settled.err()
    );
    host.run(&["clock", "stop"]);

    host.online();
    host.synced();
    host.wait("#settings.storage.used");
    host.close();
}
