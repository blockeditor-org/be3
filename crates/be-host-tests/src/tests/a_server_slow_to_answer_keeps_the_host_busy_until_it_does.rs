use super::*;

/// A request the block client sent the server keeps the host busy until it is answered: on a
/// server slow to answer, opening the storage page settles only once the server's counts came,
/// so they show without waiting for them.
#[test]
fn a_server_slow_to_answer_keeps_the_host_busy_until_it_does() {
    let server = server();
    server.slow(std::time::Duration::from_millis(400));
    let dev = server.account("Dev");
    let mut host = HostTest::own_ui_device(&dev);
    host.click("Tab \"Settings\"");
    host.wait("#settings.storage");
    host.click("#settings.storage");
    // The page opens its editor on a timer, which the stopped clock moves past; its watch then
    // asks the server.
    host.pause(100);
    assert!(
        host.shown("#settings.storage.used"),
        "the host settled before the server answered what the storage page asked"
    );
    host.close();
}
