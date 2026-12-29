use super::*;

/// Takes all the device keeps but which organizations there are (`Table::Workspaces`).
const DELETE_COPY: &str = "DELETE FROM refs WHERE kind != 10";

const SENTENCE: &str = "The server can't be reached, and there is no copy on this device to open.";

/// A device that holds nothing of its organization, started while its server cannot be reached,
/// loads only as long as it tries, then says what is wrong and when it tries again, and opens by
/// itself once it can. One whose server takes the connection and answers nothing ends the same.
#[test]
fn a_device_with_no_copy_and_no_server_says_so_until_it_reaches_it() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.synced();
    host.offline();
    host.restart_over("be-refs.sqlite3", DELETE_COPY, SENTENCE);
    host.gone("ProgressIndicator");
    host.wait("Tries again in");
    host.online();
    host.wait("Pane \"Files\"");
    host.gone(SENTENCE);
    host.synced();
    host.unreachable();
    host.restart_over("be-refs.sqlite3", DELETE_COPY, "Window");
    host.pause(2_000);
    host.wait("ProgressIndicator \"Connecting to the server\"");
    // Two in turn may wait for the same server to answer.
    host.pause(2 * 15_000);
    host.wait(SENTENCE);
    host.gone("ProgressIndicator");
    host.online();
    host.wait("Pane \"Files\"");
    host.close();
}
