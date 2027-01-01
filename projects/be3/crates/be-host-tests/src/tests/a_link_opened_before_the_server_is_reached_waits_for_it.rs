use super::*;
use be_lib_window_system::opened::OpenedWith;

/// A link pressed outside of be-host starts it: its files show from what the device keeps while
/// the link waits for the first connection, and only as that fails does it say why it can't open.
#[test]
fn a_link_opened_before_the_server_is_reached_waits_for_it() {
    let server = server();
    let mut dev = HostTest::device(&server.account("Dev"));
    let link = make_contact_link(&mut dev);
    dev.synced();
    dev.close();

    let mut host = HostTest::device(&server.account("Ada"));
    host.synced();
    server.hold_new(true);
    host.restart();
    host.open_with(OpenedWith::Link(link));
    host.pause(500);
    host.gone("Dialog \"Contacts\"");
    server.offline(true);
    server.cut();
    host.wait("This needs a connection to the server.");
    host.close();
}
