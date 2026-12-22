use super::*;

/// What `synced` waits on in the root's files pane: the dev workspace open on the test's server.
const FILES: &str = "Pane \"Files\"";

/// Longer than the block client waits for its ping's answer before it declares a connection
/// lost, on the stopped clock that only drive moves.
const PAST_PING: &str = "40000";

/// The tree once be-root's stack, signed in to the test's server, lost a connection that stopped
/// carrying anything without a word, and came back in step once the network did.
fn recovered(run: Run) -> String {
    let mut running = in_host_signed_in(be_host::BE_ROOT, run, true);
    let host = &mut running.host;
    host.drive(&["wait", FILES]);
    host.drive(&["synced"]);
    // Unreachable, as `HostTest::unreachable` has it: what it is connected by carries nothing,
    // and a new connection is accepted and never answered. The stack is not told.
    running.seams.server().hold_new(true);
    running.seams.server().stall();
    let host = &mut running.host;
    // Only its ping going unanswered past its time, which a pause reaches on the stopped clock,
    // tells it the connection is lost.
    host.drive(&["pause", PAST_PING]);
    host.drive(&["offline"]);
    // Back, as `HostTest::online` has it: what timed out is reset, and the stack is told.
    let back = running.seams.connections();
    running.seams.server().hold_new(false);
    running.seams.server().cut();
    let host = &mut running.host;
    host.drive(&["network"]);
    host.drive(&["synced"]);
    assert!(
        running.seams.connections() > back,
        "the stack connected again once the network was back"
    );
    running.host.drive(&["tree"])
}

/// be-host's root path in process meets a network that silently stops carrying anything
/// (`Server::stall` and `hold_new` on its connections in memory): drive's `offline` answers only
/// once the stack declared the connection lost, its ping unanswered past its time on the clock
/// drive moves, and once the network is back (`cut`, `network`) `synced` brings it in step again;
/// the same whether the rounds run their steps one at a time or all at once.
#[test]
fn be_hosts_root_path_declares_a_silently_dropped_connection_lost_on_its_clock_alike_one_at_a_time_and_in_parallel()
 {
    let expected = recovered(Run::OneAtATime);
    assert_eq!(
        recovered(Run::Parallel),
        expected,
        "in parallel, the same tree"
    );
}
